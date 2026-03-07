use aws_config::BehaviorVersion;
use aws_credential_types::Credentials;
use aws_sdk_s3::error::ProvideErrorMetadata;
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::Client;
use aws_smithy_http_client::Builder as HttpClientBuilder;
use aws_types::region::Region;

use rcmail_core::AppConfig;

use crate::attachments::{AttachmentObject, AttachmentObjectStore};

#[derive(Debug, Clone)]
pub struct MinioAttachmentObjectStore {
    client: Client,
    bucket: String,
}

impl MinioAttachmentObjectStore {
    pub async fn connect(config: &AppConfig) -> Result<Self, String> {
        let credentials = Credentials::new(
            config.minio_access_key.clone(),
            config.minio_secret_key.clone(),
            None,
            None,
            "rcmail-static-minio",
        );
        let http_client = HttpClientBuilder::new().build_http();
        let shared_config = aws_config::defaults(BehaviorVersion::latest())
            .http_client(http_client)
            .region(Region::new(config.minio_region.clone()))
            .credentials_provider(credentials)
            .load()
            .await;
        let service_config = aws_sdk_s3::config::Builder::from(&shared_config)
            .endpoint_url(config.minio_endpoint.clone())
            .force_path_style(true)
            .build();
        let store = Self {
            client: Client::from_conf(service_config),
            bucket: config.minio_attachments_bucket.clone(),
        };

        store.ping().await?;
        Ok(store)
    }

    pub async fn ping(&self) -> Result<(), String> {
        self.client
            .head_bucket()
            .bucket(&self.bucket)
            .send()
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

#[async_trait::async_trait]
impl AttachmentObjectStore for MinioAttachmentObjectStore {
    async fn put(&self, object_key: &str, object: AttachmentObject) -> Result<(), String> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(object_key)
            .content_type(object.content_type)
            .body(ByteStream::from(object.bytes))
            .send()
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    async fn get(&self, object_key: &str) -> Result<Option<AttachmentObject>, String> {
        match self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(object_key)
            .send()
            .await
        {
            Ok(output) => {
                let content_type = output
                    .content_type()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "application/octet-stream".to_string());
                let bytes = output
                    .body
                    .collect()
                    .await
                    .map_err(|error| error.to_string())?
                    .into_bytes()
                    .to_vec();

                Ok(Some(AttachmentObject {
                    bytes,
                    content_type,
                }))
            }
            Err(error) => {
                if let Some(service_error) = error.as_service_error() {
                    match service_error.code() {
                        Some("NoSuchKey") | Some("NotFound") => return Ok(None),
                        _ => {}
                    }
                }

                Err(error.to_string())
            }
        }
    }

    async fn delete(&self, object_key: &str) -> Result<(), String> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(object_key)
            .send()
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use rcmail_core::AppConfig;
    use uuid::Uuid;

    use crate::attachments::{AttachmentObject, AttachmentObjectStore};
    use crate::minio::MinioAttachmentObjectStore;

    #[test]
    fn minio_config_defaults_align_with_bucket_contract() {
        let config = AppConfig::from_env();

        assert_eq!(config.minio_region, "us-east-1");
        assert_eq!(config.minio_attachments_bucket, "attachments");
        assert!(config.minio_endpoint.starts_with("http://"));
    }

    #[tokio::test]
    #[ignore = "requires a live local MinIO instance"]
    async fn live_minio_round_trip() {
        let store = MinioAttachmentObjectStore::connect(&AppConfig::from_env())
            .await
            .expect("minio store should connect");
        let object_key = format!("attachments/test/live-{}.txt", Uuid::new_v4());
        let object = AttachmentObject {
            bytes: b"hello from minio".to_vec(),
            content_type: "text/plain".to_string(),
        };

        store
            .put(&object_key, object.clone())
            .await
            .expect("object should upload");
        let stored = store
            .get(&object_key)
            .await
            .expect("object lookup should succeed")
            .expect("object should exist");

        assert_eq!(stored, object);

        store
            .delete(&object_key)
            .await
            .expect("object delete should succeed");
        assert!(store
            .get(&object_key)
            .await
            .expect("object lookup should succeed")
            .is_none());
    }
}
