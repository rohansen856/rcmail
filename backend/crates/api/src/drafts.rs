use std::collections::HashMap;

use async_trait::async_trait;
use mongodb::bson::doc;
use mongodb::{Collection, Database};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tokio::sync::RwLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftMetadata {
    pub id: i64,
    pub user_id: i64,
    pub mailbox_id: i64,
    pub subject: String,
    pub to_recipients: Vec<String>,
    pub cc_recipients: Vec<String>,
    pub bcc_recipients: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftMetadataPatch {
    pub subject: Option<String>,
    pub to_recipients: Option<Vec<String>>,
    pub cc_recipients: Option<Vec<String>>,
    pub bcc_recipients: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftBody {
    pub text_body: String,
    pub html_body: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftBodyPatch {
    pub text_body: Option<String>,
    pub html_body: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct DraftBodyDocument {
    draft_id: i64,
    text_body: String,
    html_body: String,
}

#[async_trait]
pub trait DraftBodyStore: Send + Sync + std::fmt::Debug {
    async fn load(&self, draft_id: i64) -> Result<Option<DraftBody>, String>;
    async fn upsert(&self, draft_id: i64, patch: &DraftBodyPatch) -> Result<DraftBody, String>;
    async fn delete(&self, draft_id: i64) -> Result<(), String>;
    async fn copy_as_email_body(&self, draft_id: i64, email_id: i64) -> Result<(), String>;
}

#[derive(Debug, Clone)]
pub struct MongoDraftBodyStore {
    database: Database,
}

impl MongoDraftBodyStore {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl DraftBodyStore for MongoDraftBodyStore {
    async fn load(&self, draft_id: i64) -> Result<Option<DraftBody>, String> {
        load_draft_body(&self.database, draft_id)
            .await
            .map_err(|error| error.to_string())
    }

    async fn upsert(&self, draft_id: i64, patch: &DraftBodyPatch) -> Result<DraftBody, String> {
        upsert_draft_body(&self.database, draft_id, patch)
            .await
            .map_err(|error| error.to_string())
    }

    async fn delete(&self, draft_id: i64) -> Result<(), String> {
        delete_draft_body(&self.database, draft_id)
            .await
            .map_err(|error| error.to_string())
    }

    async fn copy_as_email_body(&self, draft_id: i64, email_id: i64) -> Result<(), String> {
        copy_draft_body_to_email(&self.database, draft_id, email_id)
            .await
            .map_err(|error| error.to_string())
    }
}

#[derive(Debug, Default)]
pub struct InMemoryDraftBodyStore {
    bodies: RwLock<HashMap<i64, DraftBody>>,
}

#[async_trait]
impl DraftBodyStore for InMemoryDraftBodyStore {
    async fn load(&self, draft_id: i64) -> Result<Option<DraftBody>, String> {
        Ok(self.bodies.read().await.get(&draft_id).cloned())
    }

    async fn upsert(&self, draft_id: i64, patch: &DraftBodyPatch) -> Result<DraftBody, String> {
        let mut bodies = self.bodies.write().await;
        let current = bodies.get(&draft_id).cloned().unwrap_or_default();
        let next = apply_body_patch(current, patch);
        bodies.insert(draft_id, next.clone());
        Ok(next)
    }

    async fn delete(&self, draft_id: i64) -> Result<(), String> {
        self.bodies.write().await.remove(&draft_id);
        Ok(())
    }

    async fn copy_as_email_body(&self, draft_id: i64, _email_id: i64) -> Result<(), String> {
        // In-memory store: no-op copy since tests don't need a separate email body collection
        let _body = self.bodies.read().await.get(&draft_id).cloned();
        Ok(())
    }
}

pub async fn drafts_mailbox_id(pool: &PgPool, user_id: i64) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM mailboxes WHERE user_id = $1 AND name = 'drafts'")
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

pub async fn create_draft(
    pool: &PgPool,
    user_id: i64,
    mailbox_id: i64,
) -> Result<DraftMetadata, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, i64, String, Vec<String>, Vec<String>, Vec<String>)>(
        r#"
        INSERT INTO drafts (user_id, mailbox_id)
        VALUES ($1, $2)
        RETURNING id, user_id, mailbox_id, subject, to_recipients, cc_recipients, bcc_recipients
        "#,
    )
    .bind(user_id)
    .bind(mailbox_id)
    .fetch_one(pool)
    .await
    .map(map_draft_metadata)
}

pub async fn get_draft(
    pool: &PgPool,
    user_id: i64,
    draft_id: i64,
) -> Result<Option<DraftMetadata>, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, i64, String, Vec<String>, Vec<String>, Vec<String>)>(
        r#"
        SELECT id, user_id, mailbox_id, subject, to_recipients, cc_recipients, bcc_recipients
        FROM drafts
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(draft_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map(|record| record.map(map_draft_metadata))
}

pub async fn list_drafts(pool: &PgPool, user_id: i64) -> Result<Vec<DraftMetadata>, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, i64, String, Vec<String>, Vec<String>, Vec<String>)>(
        r#"
        SELECT id, user_id, mailbox_id, subject, to_recipients, cc_recipients, bcc_recipients
        FROM drafts
        WHERE user_id = $1
        ORDER BY updated_at DESC, id DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map(|records| records.into_iter().map(map_draft_metadata).collect())
}

pub async fn update_draft_metadata(
    pool: &PgPool,
    user_id: i64,
    draft_id: i64,
    patch: &DraftMetadataPatch,
) -> Result<Option<DraftMetadata>, sqlx::Error> {
    if patch == &DraftMetadataPatch::default() {
        return get_draft(pool, user_id, draft_id).await;
    }

    sqlx::query_as::<_, (i64, i64, i64, String, Vec<String>, Vec<String>, Vec<String>)>(
        r#"
        UPDATE drafts
        SET
            subject = COALESCE($1, subject),
            to_recipients = COALESCE($2, to_recipients),
            cc_recipients = COALESCE($3, cc_recipients),
            bcc_recipients = COALESCE($4, bcc_recipients),
            updated_at = NOW()
        WHERE id = $5 AND user_id = $6
        RETURNING id, user_id, mailbox_id, subject, to_recipients, cc_recipients, bcc_recipients
        "#,
    )
    .bind(patch.subject.as_ref())
    .bind(patch.to_recipients.as_ref())
    .bind(patch.cc_recipients.as_ref())
    .bind(patch.bcc_recipients.as_ref())
    .bind(draft_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map(|record| record.map(map_draft_metadata))
}

pub async fn delete_draft(pool: &PgPool, user_id: i64, draft_id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query("DELETE FROM drafts WHERE id = $1 AND user_id = $2")
        .bind(draft_id)
        .bind(user_id)
        .execute(pool)
        .await
        .map(|result| result.rows_affected() > 0)
}

pub async fn load_draft_body(
    database: &Database,
    draft_id: i64,
) -> Result<Option<DraftBody>, mongodb::error::Error> {
    draft_body_collection(database)
        .find_one(doc! { "draft_id": draft_id })
        .await
        .map(|document| document.map(map_draft_body))
}

pub async fn upsert_draft_body(
    database: &Database,
    draft_id: i64,
    patch: &DraftBodyPatch,
) -> Result<DraftBody, mongodb::error::Error> {
    let current = load_draft_body(database, draft_id)
        .await?
        .unwrap_or_default();
    let next = apply_body_patch(current, patch);
    let document = DraftBodyDocument {
        draft_id,
        text_body: next.text_body.clone(),
        html_body: next.html_body.clone(),
    };

    draft_body_collection(database)
        .replace_one(doc! { "draft_id": draft_id }, document)
        .upsert(true)
        .await?;

    Ok(next)
}

pub async fn delete_draft_body(
    database: &Database,
    draft_id: i64,
) -> Result<(), mongodb::error::Error> {
    draft_body_collection(database)
        .delete_one(doc! { "draft_id": draft_id })
        .await
        .map(|_| ())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EmailBodyDocument {
    email_id: i64,
    text_body: String,
    html_body: String,
}

pub async fn copy_draft_body_to_email(
    database: &Database,
    draft_id: i64,
    email_id: i64,
) -> Result<(), mongodb::error::Error> {
    let draft_body = load_draft_body(database, draft_id).await?;
    let body = draft_body.unwrap_or_default();

    let document = EmailBodyDocument {
        email_id,
        text_body: body.text_body,
        html_body: body.html_body,
    };

    database
        .collection::<EmailBodyDocument>("email_bodies")
        .insert_one(document)
        .await?;

    Ok(())
}

fn draft_body_collection(database: &Database) -> Collection<DraftBodyDocument> {
    database.collection("draft_bodies")
}

fn apply_body_patch(current: DraftBody, patch: &DraftBodyPatch) -> DraftBody {
    DraftBody {
        text_body: patch
            .text_body
            .as_ref()
            .cloned()
            .unwrap_or(current.text_body),
        html_body: patch
            .html_body
            .as_ref()
            .cloned()
            .unwrap_or(current.html_body),
    }
}

fn map_draft_metadata(
    (id, user_id, mailbox_id, subject, to_recipients, cc_recipients, bcc_recipients): (
        i64,
        i64,
        i64,
        String,
        Vec<String>,
        Vec<String>,
        Vec<String>,
    ),
) -> DraftMetadata {
    DraftMetadata {
        id,
        user_id,
        mailbox_id,
        subject,
        to_recipients,
        cc_recipients,
        bcc_recipients,
    }
}

fn map_draft_body(document: DraftBodyDocument) -> DraftBody {
    DraftBody {
        text_body: document.text_body,
        html_body: document.html_body,
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use crate::db;
    use crate::drafts::{
        apply_body_patch, create_draft, delete_draft, drafts_mailbox_id, get_draft, list_drafts,
        update_draft_metadata, DraftBody, DraftBodyPatch, DraftMetadataPatch,
    };

    const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

    #[test]
    fn apply_body_patch_preserves_omitted_fields() {
        let current = DraftBody {
            text_body: "plain".to_string(),
            html_body: "<p>html</p>".to_string(),
        };
        let patch = DraftBodyPatch {
            text_body: Some("updated".to_string()),
            html_body: None,
        };

        let next = apply_body_patch(current, &patch);

        assert_eq!(
            next,
            DraftBody {
                text_body: "updated".to_string(),
                html_body: "<p>html</p>".to_string(),
            }
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn create_and_get_draft(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let mailbox_id = drafts_mailbox_id(&pool, user.id)
            .await
            .expect("draft mailbox query should succeed")
            .expect("draft mailbox should exist");

        let draft = create_draft(&pool, user.id, mailbox_id)
            .await
            .expect("draft should be created");
        let loaded = get_draft(&pool, user.id, draft.id)
            .await
            .expect("draft lookup should succeed")
            .expect("draft should exist");

        assert_eq!(loaded.id, draft.id);
        assert_eq!(loaded.subject, "");
        assert!(loaded.to_recipients.is_empty());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn list_drafts_returns_latest_first(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let mailbox_id = drafts_mailbox_id(&pool, user.id)
            .await
            .expect("draft mailbox query should succeed")
            .expect("draft mailbox should exist");

        let first = create_draft(&pool, user.id, mailbox_id)
            .await
            .expect("first draft should be created");
        let second = create_draft(&pool, user.id, mailbox_id)
            .await
            .expect("second draft should be created");

        let drafts = list_drafts(&pool, user.id)
            .await
            .expect("draft listing should succeed");

        assert_eq!(drafts.len(), 2);
        assert_eq!(drafts[0].id, second.id);
        assert_eq!(drafts[1].id, first.id);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn update_draft_metadata_applies_partial_patch(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let mailbox_id = drafts_mailbox_id(&pool, user.id)
            .await
            .expect("draft mailbox query should succeed")
            .expect("draft mailbox should exist");
        let draft = create_draft(&pool, user.id, mailbox_id)
            .await
            .expect("draft should be created");

        let updated = update_draft_metadata(
            &pool,
            user.id,
            draft.id,
            &DraftMetadataPatch {
                subject: Some("Launch plan".to_string()),
                to_recipients: Some(vec!["bob@rcmail.local".to_string()]),
                cc_recipients: None,
                bcc_recipients: Some(Vec::new()),
            },
        )
        .await
        .expect("draft update should succeed")
        .expect("draft should still exist");

        assert_eq!(updated.subject, "Launch plan");
        assert_eq!(updated.to_recipients, vec!["bob@rcmail.local".to_string()]);
        assert!(updated.cc_recipients.is_empty());
        assert!(updated.bcc_recipients.is_empty());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn delete_draft_removes_owned_record(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let mailbox_id = drafts_mailbox_id(&pool, user.id)
            .await
            .expect("draft mailbox query should succeed")
            .expect("draft mailbox should exist");
        let draft = create_draft(&pool, user.id, mailbox_id)
            .await
            .expect("draft should be created");

        let deleted = delete_draft(&pool, user.id, draft.id)
            .await
            .expect("draft delete should succeed");

        assert!(deleted);
        assert!(get_draft(&pool, user.id, draft.id)
            .await
            .expect("draft lookup should succeed")
            .is_none());
    }

    async fn seed_user(pool: &PgPool, email: &str) -> db::UserRecord {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");

        db::create_user_with_mailboxes(pool, email, &password_hash, &DEFAULT_MAILBOXES)
            .await
            .expect("seed user should be created")
    }
}
