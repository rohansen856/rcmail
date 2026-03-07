use std::collections::HashMap;

use async_trait::async_trait;
use sqlx::PgPool;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentRecord {
    pub id: i64,
    pub user_id: i64,
    pub draft_id: i64,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub object_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentObject {
    pub bytes: Vec<u8>,
    pub content_type: String,
}

#[async_trait]
pub trait AttachmentObjectStore: Send + Sync + std::fmt::Debug {
    async fn put(&self, object_key: &str, object: AttachmentObject) -> Result<(), String>;
    async fn get(&self, object_key: &str) -> Result<Option<AttachmentObject>, String>;
    async fn delete(&self, object_key: &str) -> Result<(), String>;
}

#[derive(Debug, Default)]
pub struct InMemoryAttachmentObjectStore {
    objects: RwLock<HashMap<String, AttachmentObject>>,
}

#[async_trait]
impl AttachmentObjectStore for InMemoryAttachmentObjectStore {
    async fn put(&self, object_key: &str, object: AttachmentObject) -> Result<(), String> {
        self.objects
            .write()
            .await
            .insert(object_key.to_string(), object);
        Ok(())
    }

    async fn get(&self, object_key: &str) -> Result<Option<AttachmentObject>, String> {
        Ok(self.objects.read().await.get(object_key).cloned())
    }

    async fn delete(&self, object_key: &str) -> Result<(), String> {
        self.objects.write().await.remove(object_key);
        Ok(())
    }
}

pub fn draft_attachment_object_key(user_id: i64, draft_id: i64, file_name: &str) -> String {
    let safe_file_name = sanitize_file_name(file_name);
    let object_id = Uuid::new_v4();

    format!("attachments/{user_id}/{draft_id}/{object_id}-{safe_file_name}")
}

pub async fn insert_attachment(
    pool: &PgPool,
    user_id: i64,
    draft_id: i64,
    file_name: &str,
    content_type: &str,
    size_bytes: i64,
    object_key: &str,
) -> Result<AttachmentRecord, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, i64, String, String, i64, String)>(
        r#"
        INSERT INTO attachments (user_id, draft_id, file_name, content_type, size_bytes, object_key)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, user_id, draft_id, file_name, content_type, size_bytes, object_key
        "#,
    )
    .bind(user_id)
    .bind(draft_id)
    .bind(file_name)
    .bind(content_type)
    .bind(size_bytes)
    .bind(object_key)
    .fetch_one(pool)
    .await
    .map(map_attachment_record)
}

pub async fn find_attachment_by_id(
    pool: &PgPool,
    user_id: i64,
    attachment_id: i64,
) -> Result<Option<AttachmentRecord>, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, i64, String, String, i64, String)>(
        r#"
        SELECT id, user_id, draft_id, file_name, content_type, size_bytes, object_key
        FROM attachments
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(attachment_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map(|record| record.map(map_attachment_record))
}

pub async fn list_draft_attachments(
    pool: &PgPool,
    user_id: i64,
    draft_id: i64,
) -> Result<Vec<AttachmentRecord>, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, i64, String, String, i64, String)>(
        r#"
        SELECT id, user_id, draft_id, file_name, content_type, size_bytes, object_key
        FROM attachments
        WHERE user_id = $1 AND draft_id = $2
        ORDER BY created_at DESC, id DESC
        "#,
    )
    .bind(user_id)
    .bind(draft_id)
    .fetch_all(pool)
    .await
    .map(|records| records.into_iter().map(map_attachment_record).collect())
}

pub async fn delete_attachment(
    pool: &PgPool,
    user_id: i64,
    attachment_id: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query("DELETE FROM attachments WHERE id = $1 AND user_id = $2")
        .bind(attachment_id)
        .bind(user_id)
        .execute(pool)
        .await
        .map(|result| result.rows_affected() > 0)
}

fn sanitize_file_name(file_name: &str) -> String {
    let sanitized: String = file_name
        .chars()
        .map(|ch| match ch {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '-' | '_' => ch,
            _ => '_',
        })
        .collect();

    if sanitized.is_empty() {
        "attachment.bin".to_string()
    } else {
        sanitized
    }
}

fn map_attachment_record(
    (id, user_id, draft_id, file_name, content_type, size_bytes, object_key): (
        i64,
        i64,
        i64,
        String,
        String,
        i64,
        String,
    ),
) -> AttachmentRecord {
    AttachmentRecord {
        id,
        user_id,
        draft_id,
        file_name,
        content_type,
        size_bytes,
        object_key,
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use crate::attachments::{
        delete_attachment, draft_attachment_object_key, find_attachment_by_id, insert_attachment,
        list_draft_attachments, AttachmentObject, AttachmentObjectStore,
        InMemoryAttachmentObjectStore,
    };
    use crate::db;
    use crate::drafts::{create_draft, drafts_mailbox_id, DraftMetadata};

    const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

    #[test]
    fn draft_attachment_object_key_preserves_expected_prefix() {
        let key = draft_attachment_object_key(42, 7, "hello world?.pdf");

        assert!(key.starts_with("attachments/42/7/"));
        assert!(key.ends_with("hello_world_.pdf"));
    }

    #[actix_web::test]
    async fn in_memory_attachment_store_round_trips_objects() {
        let store = InMemoryAttachmentObjectStore::default();
        let object = AttachmentObject {
            bytes: b"hello".to_vec(),
            content_type: "text/plain".to_string(),
        };

        store
            .put("attachments/1/1/test.txt", object.clone())
            .await
            .expect("object should be stored");
        let stored = store
            .get("attachments/1/1/test.txt")
            .await
            .expect("object lookup should succeed")
            .expect("object should exist");

        assert_eq!(stored, object);

        store
            .delete("attachments/1/1/test.txt")
            .await
            .expect("object delete should succeed");
        assert!(store
            .get("attachments/1/1/test.txt")
            .await
            .expect("object lookup should succeed")
            .is_none());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn insert_and_find_attachment_for_owned_draft(pool: PgPool) {
        let (user, draft) = seed_draft(&pool, "alice@rcmail.local").await;
        let object_key = draft_attachment_object_key(user.id, draft.id, "report.pdf");

        let attachment = insert_attachment(
            &pool,
            user.id,
            draft.id,
            "report.pdf",
            "application/pdf",
            1024,
            &object_key,
        )
        .await
        .expect("attachment should be inserted");
        let found = find_attachment_by_id(&pool, user.id, attachment.id)
            .await
            .expect("attachment lookup should succeed")
            .expect("attachment should exist");

        assert_eq!(found.file_name, "report.pdf");
        assert_eq!(found.content_type, "application/pdf");
        assert_eq!(found.size_bytes, 1024);
        assert_eq!(found.object_key, object_key);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn list_draft_attachments_is_scoped_to_owned_draft(pool: PgPool) {
        let (alice, alice_draft) = seed_draft(&pool, "alice@rcmail.local").await;
        let (bob, bob_draft) = seed_draft(&pool, "bob@rcmail.local").await;

        let alice_key = draft_attachment_object_key(alice.id, alice_draft.id, "alice.txt");
        insert_attachment(
            &pool,
            alice.id,
            alice_draft.id,
            "alice.txt",
            "text/plain",
            5,
            &alice_key,
        )
        .await
        .expect("alice attachment should be inserted");

        let bob_key = draft_attachment_object_key(bob.id, bob_draft.id, "bob.txt");
        insert_attachment(
            &pool,
            bob.id,
            bob_draft.id,
            "bob.txt",
            "text/plain",
            3,
            &bob_key,
        )
        .await
        .expect("bob attachment should be inserted");

        let alice_attachments = list_draft_attachments(&pool, alice.id, alice_draft.id)
            .await
            .expect("attachment listing should succeed");

        assert_eq!(alice_attachments.len(), 1);
        assert_eq!(alice_attachments[0].file_name, "alice.txt");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn delete_attachment_removes_owned_record(pool: PgPool) {
        let (user, draft) = seed_draft(&pool, "alice@rcmail.local").await;
        let object_key = draft_attachment_object_key(user.id, draft.id, "report.pdf");

        let attachment = insert_attachment(
            &pool,
            user.id,
            draft.id,
            "report.pdf",
            "application/pdf",
            1024,
            &object_key,
        )
        .await
        .expect("attachment should be inserted");

        let deleted = delete_attachment(&pool, user.id, attachment.id)
            .await
            .expect("attachment delete should succeed");

        assert!(deleted);
        assert!(find_attachment_by_id(&pool, user.id, attachment.id)
            .await
            .expect("attachment lookup should succeed")
            .is_none());
    }

    async fn seed_draft(pool: &PgPool, email: &str) -> (db::UserRecord, DraftMetadata) {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");
        let user = db::create_user_with_mailboxes(pool, email, &password_hash, &DEFAULT_MAILBOXES)
            .await
            .expect("seed user should be created");
        let mailbox_id = drafts_mailbox_id(pool, user.id)
            .await
            .expect("draft mailbox lookup should succeed")
            .expect("draft mailbox should exist");
        let draft = create_draft(pool, user.id, mailbox_id)
            .await
            .expect("draft should be created");

        (user, draft)
    }
}
