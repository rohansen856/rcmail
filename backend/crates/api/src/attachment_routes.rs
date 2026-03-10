use actix_multipart::Multipart;
use actix_web::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use actix_web::{delete, get, post, web, HttpRequest, HttpResponse, Responder};
use futures_util::StreamExt;
use serde::Serialize;

use crate::app::AppState;
use crate::attachments::{self, AttachmentObject, AttachmentRecord};
use crate::auth::{access_user_id, internal_error, json_error};
use crate::drafts;

const DEFAULT_CONTENT_TYPE: &str = "application/octet-stream";

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct AttachmentResponse {
    pub id: i64,
    pub draft_id: i64,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: i64,
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(upload_draft_attachment)
        .service(list_draft_attachments_handler)
        .service(download_attachment)
        .service(delete_attachment_handler);
}

#[post("/drafts/{draft_id}/attachments")]
async fn upload_draft_attachment(
    state: web::Data<AppState>,
    request: HttpRequest,
    path: web::Path<i64>,
    multipart: Multipart,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(user_id) => user_id,
        Err(response) => return response,
    };
    let draft_id = path.into_inner();

    match drafts::get_draft(pool, user_id, draft_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return json_error(HttpResponse::NotFound(), "draft not found"),
        Err(error) => return internal_error(&error.to_string()),
    }

    let upload = match read_upload(multipart).await {
        Ok(upload) => upload,
        Err(response) => return response,
    };
    let object_key = attachments::draft_attachment_object_key(user_id, draft_id, &upload.file_name);
    let object = AttachmentObject {
        bytes: upload.bytes,
        content_type: upload.content_type.clone(),
    };

    if let Err(error) = state.attachment_object_store.put(&object_key, object).await {
        return internal_error(&error);
    }

    let attachment = match attachments::insert_attachment(
        pool,
        user_id,
        draft_id,
        &upload.file_name,
        &upload.content_type,
        upload.size_bytes,
        &object_key,
    )
    .await
    {
        Ok(attachment) => attachment,
        Err(error) => {
            let _ = state.attachment_object_store.delete(&object_key).await;
            return internal_error(&error.to_string());
        }
    };

    HttpResponse::Created().json(map_attachment_response(attachment))
}

#[get("/drafts/{draft_id}/attachments")]
async fn list_draft_attachments_handler(
    state: web::Data<AppState>,
    request: HttpRequest,
    path: web::Path<i64>,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(user_id) => user_id,
        Err(response) => return response,
    };
    let draft_id = path.into_inner();

    match drafts::get_draft(pool, user_id, draft_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return json_error(HttpResponse::NotFound(), "draft not found"),
        Err(error) => return internal_error(&error.to_string()),
    }

    match attachments::list_draft_attachments(pool, user_id, draft_id).await {
        Ok(attachments) => HttpResponse::Ok().json(
            attachments
                .into_iter()
                .map(map_attachment_response)
                .collect::<Vec<_>>(),
        ),
        Err(error) => internal_error(&error.to_string()),
    }
}

#[get("/attachments/{attachment_id}")]
async fn download_attachment(
    state: web::Data<AppState>,
    request: HttpRequest,
    path: web::Path<i64>,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => return json_error(HttpResponse::ServiceUnavailable(), "database not configured"),
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(user_id) => user_id,
        Err(response) => return response,
    };
    let attachment_id = path.into_inner();

    let attachment = match attachments::find_attachment_by_id(pool, user_id, attachment_id).await {
        Ok(Some(attachment)) => attachment,
        Ok(None) => return json_error(HttpResponse::NotFound(), "attachment not found"),
        Err(error) => return internal_error(&error.to_string()),
    };
    let object = match state
        .attachment_object_store
        .get(&attachment.object_key)
        .await
    {
        Ok(Some(object)) => object,
        Ok(None) => return json_error(HttpResponse::NotFound(), "attachment content not found"),
        Err(error) => return internal_error(&error),
    };

    HttpResponse::Ok()
        .insert_header((CONTENT_TYPE, object.content_type))
        .insert_header((
            CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", attachment.file_name),
        ))
        .body(object.bytes)
}

#[delete("/attachments/{attachment_id}")]
async fn delete_attachment_handler(
    state: web::Data<AppState>,
    request: HttpRequest,
    path: web::Path<i64>,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => return json_error(HttpResponse::ServiceUnavailable(), "database not configured"),
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(user_id) => user_id,
        Err(response) => return response,
    };
    let attachment_id = path.into_inner();

    let attachment = match attachments::find_attachment_by_id(pool, user_id, attachment_id).await {
        Ok(Some(attachment)) => attachment,
        Ok(None) => return json_error(HttpResponse::NotFound(), "attachment not found"),
        Err(error) => return internal_error(&error.to_string()),
    };

    match attachments::delete_attachment(pool, user_id, attachment.id).await {
        Ok(true) => {}
        Ok(false) => return json_error(HttpResponse::NotFound(), "attachment not found"),
        Err(error) => return internal_error(&error.to_string()),
    }

    if let Err(error) = state
        .attachment_object_store
        .delete(&attachment.object_key)
        .await
    {
        return internal_error(&error);
    }

    HttpResponse::NoContent().finish()
}

struct UploadPayload {
    file_name: String,
    content_type: String,
    bytes: Vec<u8>,
    size_bytes: i64,
}

async fn read_upload(mut multipart: Multipart) -> Result<UploadPayload, HttpResponse> {
    let Some(item) = multipart.next().await else {
        return Err(json_error(
            HttpResponse::BadRequest(),
            "multipart body is empty",
        ));
    };
    let mut field = item.map_err(|error| internal_error(&error.to_string()))?;
    let file_name = field
        .content_disposition()
        .and_then(|content_disposition| content_disposition.get_filename())
        .map(ToString::to_string)
        .ok_or_else(|| json_error(HttpResponse::BadRequest(), "missing attachment filename"))?;
    let content_type = field
        .content_type()
        .map(ToString::to_string)
        .unwrap_or_else(|| DEFAULT_CONTENT_TYPE.to_string());
    let mut bytes = Vec::new();

    while let Some(chunk) = field.next().await {
        let chunk = chunk.map_err(|error| internal_error(&error.to_string()))?;
        bytes.extend_from_slice(&chunk);
    }

    let size_bytes = i64::try_from(bytes.len())
        .map_err(|_| internal_error("attachment is too large to store"))?;

    Ok(UploadPayload {
        file_name,
        content_type,
        bytes,
        size_bytes,
    })
}

fn map_attachment_response(attachment: AttachmentRecord) -> AttachmentResponse {
    AttachmentResponse {
        id: attachment.id,
        draft_id: attachment.draft_id,
        file_name: attachment.file_name,
        content_type: attachment.content_type,
        size_bytes: attachment.size_bytes,
    }
}

#[cfg(test)]
mod tests {
    use actix_web::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
    use actix_web::{http::StatusCode, test, web, App};
    use sqlx::PgPool;

    use rcmail_core::{auth::issue_access_token, AppConfig};

    use crate::app::{app_config, AppState};
    use crate::attachments;
    use crate::db;
    use crate::drafts::{create_draft, drafts_mailbox_id};

    const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

    #[sqlx::test(migrations = "../../migrations")]
    async fn upload_draft_attachment_persists_metadata_and_object(pool: PgPool) {
        let config = AppConfig::from_env();
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let draft = seed_draft(&pool, user.id).await;
        let access_token = access_token(&config, user.id, &user.email);
        let state = AppState::new(config.clone(), Some(pool.clone()), None);
        let attachment_store = state.attachment_object_store.clone();
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let boundary = "boundary-123";
        let request = test::TestRequest::post()
            .uri(&format!("/drafts/{}/attachments", draft.id))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .insert_header((
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}"),
            ))
            .set_payload(multipart_body(
                boundary,
                "report.txt",
                "text/plain",
                b"hello report",
            ))
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::CREATED);
        let body: serde_json::Value = test::read_body_json(response).await;
        let attachment_id = body["id"].as_i64().expect("attachment id should exist");
        let stored = attachments::find_attachment_by_id(&pool, user.id, attachment_id)
            .await
            .expect("attachment lookup should succeed")
            .expect("attachment should exist");
        let stored_object = attachment_store
            .get(&stored.object_key)
            .await
            .expect("object lookup should succeed")
            .expect("object should exist");

        assert_eq!(body["file_name"], "report.txt");
        assert_eq!(body["content_type"], "text/plain");
        assert_eq!(stored_object.bytes, b"hello report".to_vec());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn list_draft_attachments_returns_uploaded_records(pool: PgPool) {
        let config = AppConfig::from_env();
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let draft = seed_draft(&pool, user.id).await;
        let access_token = access_token(&config, user.id, &user.email);
        let state = AppState::new(config.clone(), Some(pool.clone()), None);
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let upload_request = test::TestRequest::post()
            .uri(&format!("/drafts/{}/attachments", draft.id))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .insert_header(("Content-Type", "multipart/form-data; boundary=boundary-123"))
            .set_payload(multipart_body(
                "boundary-123",
                "report.txt",
                "text/plain",
                b"hello report",
            ))
            .to_request();
        let upload_response = test::call_service(&app, upload_request).await;
        assert_eq!(upload_response.status(), StatusCode::CREATED);

        let list_request = test::TestRequest::get()
            .uri(&format!("/drafts/{}/attachments", draft.id))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .to_request();
        let list_response = test::call_service(&app, list_request).await;

        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body: serde_json::Value = test::read_body_json(list_response).await;
        let attachments = list_body
            .as_array()
            .expect("attachment list should be an array");

        assert_eq!(attachments.len(), 1);
        assert_eq!(attachments[0]["file_name"], "report.txt");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn download_attachment_returns_stored_bytes(pool: PgPool) {
        let config = AppConfig::from_env();
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let draft = seed_draft(&pool, user.id).await;
        let access_token = access_token(&config, user.id, &user.email);
        let state = AppState::new(config.clone(), Some(pool.clone()), None);
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let upload_request = test::TestRequest::post()
            .uri(&format!("/drafts/{}/attachments", draft.id))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .insert_header(("Content-Type", "multipart/form-data; boundary=boundary-123"))
            .set_payload(multipart_body(
                "boundary-123",
                "report.txt",
                "text/plain",
                b"hello report",
            ))
            .to_request();
        let upload_response = test::call_service(&app, upload_request).await;
        let upload_body: serde_json::Value = test::read_body_json(upload_response).await;
        let attachment_id = upload_body["id"].as_i64().expect("attachment id should exist");

        let download_request = test::TestRequest::get()
            .uri(&format!("/attachments/{attachment_id}"))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .to_request();
        let download_response = test::call_service(&app, download_request).await;

        assert_eq!(download_response.status(), StatusCode::OK);
        assert_eq!(
            download_response
                .headers()
                .get(CONTENT_TYPE)
                .expect("content type header should exist"),
            "text/plain"
        );
        assert_eq!(
            download_response
                .headers()
                .get(CONTENT_DISPOSITION)
                .expect("content disposition header should exist"),
            "attachment; filename=\"report.txt\""
        );
        let bytes = test::read_body(download_response).await;
        assert_eq!(bytes.as_ref(), b"hello report");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn delete_attachment_removes_metadata_and_object(pool: PgPool) {
        let config = AppConfig::from_env();
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let draft = seed_draft(&pool, user.id).await;
        let access_token = access_token(&config, user.id, &user.email);
        let state = AppState::new(config.clone(), Some(pool.clone()), None);
        let attachment_store = state.attachment_object_store.clone();
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let upload_request = test::TestRequest::post()
            .uri(&format!("/drafts/{}/attachments", draft.id))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .insert_header(("Content-Type", "multipart/form-data; boundary=boundary-123"))
            .set_payload(multipart_body(
                "boundary-123",
                "report.txt",
                "text/plain",
                b"hello report",
            ))
            .to_request();
        let upload_response = test::call_service(&app, upload_request).await;
        let upload_body: serde_json::Value = test::read_body_json(upload_response).await;
        let attachment_id = upload_body["id"].as_i64().expect("attachment id should exist");
        let attachment = attachments::find_attachment_by_id(&pool, user.id, attachment_id)
            .await
            .expect("attachment lookup should succeed")
            .expect("attachment should exist");

        let delete_request = test::TestRequest::delete()
            .uri(&format!("/attachments/{attachment_id}"))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .to_request();
        let delete_response = test::call_service(&app, delete_request).await;

        assert_eq!(delete_response.status(), StatusCode::NO_CONTENT);
        assert!(
            attachments::find_attachment_by_id(&pool, user.id, attachment_id)
                .await
                .expect("attachment lookup should succeed")
                .is_none()
        );
        assert!(
            attachment_store
                .get(&attachment.object_key)
                .await
                .expect("object lookup should succeed")
                .is_none()
        );
    }

    fn multipart_body(
        boundary: &str,
        file_name: &str,
        content_type: &str,
        contents: &[u8],
    ) -> Vec<u8> {
        let mut body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(contents);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        body
    }

    fn access_token(config: &AppConfig, user_id: i64, email: &str) -> String {
        issue_access_token(config, user_id.to_string(), email.to_string())
            .expect("access token should be issued")
    }

    async fn seed_user(pool: &PgPool, email: &str) -> db::UserRecord {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");

        db::create_user_with_mailboxes(pool, email, &password_hash, &DEFAULT_MAILBOXES)
            .await
            .expect("seed user should be created")
    }

    async fn seed_draft(pool: &PgPool, user_id: i64) -> crate::drafts::DraftMetadata {
        let mailbox_id = drafts_mailbox_id(pool, user_id)
            .await
            .expect("draft mailbox lookup should succeed")
            .expect("draft mailbox should exist");

        create_draft(pool, user_id, mailbox_id)
            .await
            .expect("draft should be created")
    }
}
