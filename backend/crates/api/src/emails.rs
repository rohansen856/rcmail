use serde::{Deserialize, Serialize};
use sqlx::PgPool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    Accepted,
    Queued,
    Sending,
    Sent,
    Deferred,
    Failed,
}

impl DeliveryStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Queued => "queued",
            Self::Sending => "sending",
            Self::Sent => "sent",
            Self::Deferred => "deferred",
            Self::Failed => "failed",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "accepted" => Some(Self::Accepted),
            "queued" => Some(Self::Queued),
            "sending" => Some(Self::Sending),
            "sent" => Some(Self::Sent),
            "deferred" => Some(Self::Deferred),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailRecord {
    pub id: i64,
    pub user_id: i64,
    pub mailbox_id: i64,
    pub subject: String,
    pub message_id: String,
    pub in_reply_to: String,
    pub thread_id: String,
    pub has_attachment: bool,
    pub is_read: bool,
    pub is_starred: bool,
    pub delivery_status: DeliveryStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailRecipientRecord {
    pub id: i64,
    pub email_id: i64,
    pub recipient: String,
    pub recipient_type: String,
}

pub async fn sent_mailbox_id(pool: &PgPool, user_id: i64) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM mailboxes WHERE user_id = $1 AND name = 'sent'")
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

pub async fn inbox_mailbox_id(pool: &PgPool, user_id: i64) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM mailboxes WHERE user_id = $1 AND name = 'inbox'")
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

pub async fn spam_mailbox_id(pool: &PgPool, user_id: i64) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM mailboxes WHERE user_id = $1 AND name = 'spam'")
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

pub async fn find_email_by_message_id(
    pool: &PgPool,
    message_id: &str,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM emails WHERE message_id = $1")
        .bind(message_id)
        .fetch_optional(pool)
        .await
}

pub async fn insert_email(
    pool: &PgPool,
    user_id: i64,
    mailbox_id: i64,
    subject: &str,
    message_id: &str,
    in_reply_to: &str,
    thread_id: &str,
    has_attachment: bool,
    delivery_status: DeliveryStatus,
) -> Result<EmailRecord, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, i64, String, String, String, String, bool, bool, bool, String)>(
        r#"
        INSERT INTO emails (user_id, mailbox_id, subject, message_id, in_reply_to, thread_id, has_attachment, is_read, delivery_status)
        VALUES ($1, $2, $3, $4, $5, $6, $7, TRUE, $8)
        RETURNING id, user_id, mailbox_id, subject, message_id, in_reply_to, thread_id, has_attachment, is_read, is_starred, delivery_status
        "#,
    )
    .bind(user_id)
    .bind(mailbox_id)
    .bind(subject)
    .bind(message_id)
    .bind(in_reply_to)
    .bind(thread_id)
    .bind(has_attachment)
    .bind(delivery_status.as_str())
    .fetch_one(pool)
    .await
    .map(map_email_record)
}

pub async fn insert_email_recipients(
    pool: &PgPool,
    email_id: i64,
    recipients: &[(String, String)],
) -> Result<Vec<EmailRecipientRecord>, sqlx::Error> {
    let mut records = Vec::with_capacity(recipients.len());

    for (recipient, recipient_type) in recipients {
        let record = sqlx::query_as::<_, (i64, i64, String, String)>(
            r#"
            INSERT INTO email_recipients (email_id, recipient, recipient_type)
            VALUES ($1, $2, $3)
            RETURNING id, email_id, recipient, recipient_type
            "#,
        )
        .bind(email_id)
        .bind(recipient)
        .bind(recipient_type)
        .fetch_one(pool)
        .await
        .map(map_email_recipient_record)?;

        records.push(record);
    }

    Ok(records)
}

pub async fn find_email_by_id(
    pool: &PgPool,
    user_id: i64,
    email_id: i64,
) -> Result<Option<EmailRecord>, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, i64, String, String, String, String, bool, bool, bool, String)>(
        r#"
        SELECT id, user_id, mailbox_id, subject, message_id, in_reply_to, thread_id, has_attachment, is_read, is_starred, delivery_status
        FROM emails
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(email_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map(|record| record.map(map_email_record))
}

pub async fn list_email_recipients(
    pool: &PgPool,
    email_id: i64,
) -> Result<Vec<EmailRecipientRecord>, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, String, String)>(
        r#"
        SELECT id, email_id, recipient, recipient_type
        FROM email_recipients
        WHERE email_id = $1
        ORDER BY id
        "#,
    )
    .bind(email_id)
    .fetch_all(pool)
    .await
    .map(|records| records.into_iter().map(map_email_recipient_record).collect())
}

pub async fn update_delivery_status(
    pool: &PgPool,
    user_id: i64,
    email_id: i64,
    status: DeliveryStatus,
) -> Result<bool, sqlx::Error> {
    sqlx::query("UPDATE emails SET delivery_status = $1 WHERE id = $2 AND user_id = $3")
        .bind(status.as_str())
        .bind(email_id)
        .bind(user_id)
        .execute(pool)
        .await
        .map(|result| result.rows_affected() > 0)
}

pub async fn reassign_attachments(
    pool: &PgPool,
    user_id: i64,
    draft_id: i64,
    email_id: i64,
) -> Result<u64, sqlx::Error> {
    sqlx::query(
        "UPDATE attachments SET email_id = $1 WHERE draft_id = $2 AND user_id = $3",
    )
    .bind(email_id)
    .bind(draft_id)
    .bind(user_id)
    .execute(pool)
    .await
    .map(|result| result.rows_affected())
}

fn map_email_record(
    (id, user_id, mailbox_id, subject, message_id, in_reply_to, thread_id, has_attachment, is_read, is_starred, delivery_status): (
        i64, i64, i64, String, String, String, String, bool, bool, bool, String,
    ),
) -> EmailRecord {
    EmailRecord {
        id,
        user_id,
        mailbox_id,
        subject,
        message_id,
        in_reply_to,
        thread_id,
        has_attachment,
        is_read,
        is_starred,
        delivery_status: DeliveryStatus::from_str(&delivery_status)
            .unwrap_or(DeliveryStatus::Accepted),
    }
}

fn map_email_recipient_record(
    (id, email_id, recipient, recipient_type): (i64, i64, String, String),
) -> EmailRecipientRecord {
    EmailRecipientRecord {
        id,
        email_id,
        recipient,
        recipient_type,
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use crate::db;
    use crate::emails::{
        find_email_by_id, insert_email, insert_email_recipients, list_email_recipients,
        reassign_attachments, sent_mailbox_id, update_delivery_status, DeliveryStatus,
    };

    const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

    #[sqlx::test(migrations = "../../migrations")]
    async fn insert_email_stores_metadata(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let sent_id = sent_mailbox_id(&pool, user.id)
            .await
            .expect("sent mailbox query should succeed")
            .expect("sent mailbox should exist");

        let email = insert_email(
            &pool,
            user.id,
            sent_id,
            "Hello World",
            "<msg-001@rcmail.local>",
            "",
            "thread-001",
            false,
            DeliveryStatus::Accepted,
        )
        .await
        .expect("email should be inserted");

        assert_eq!(email.subject, "Hello World");
        assert_eq!(email.message_id, "<msg-001@rcmail.local>");
        assert_eq!(email.delivery_status, DeliveryStatus::Accepted);
        assert!(email.is_read);
        assert!(!email.is_starred);
        assert!(!email.has_attachment);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn insert_email_recipients_creates_records(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let sent_id = sent_mailbox_id(&pool, user.id)
            .await
            .expect("sent mailbox query should succeed")
            .expect("sent mailbox should exist");

        let email = insert_email(
            &pool,
            user.id,
            sent_id,
            "Test",
            "<msg-002@rcmail.local>",
            "",
            "thread-002",
            false,
            DeliveryStatus::Accepted,
        )
        .await
        .expect("email should be inserted");

        let recipients = vec![
            ("bob@rcmail.local".to_string(), "to".to_string()),
            ("carol@rcmail.local".to_string(), "cc".to_string()),
        ];

        let inserted = insert_email_recipients(&pool, email.id, &recipients)
            .await
            .expect("recipients should be inserted");

        assert_eq!(inserted.len(), 2);
        assert_eq!(inserted[0].recipient, "bob@rcmail.local");
        assert_eq!(inserted[0].recipient_type, "to");
        assert_eq!(inserted[1].recipient, "carol@rcmail.local");
        assert_eq!(inserted[1].recipient_type, "cc");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn find_email_by_id_returns_owned_email(pool: PgPool) {
        let alice = seed_user(&pool, "alice@rcmail.local").await;
        let bob = seed_user(&pool, "bob@rcmail.local").await;
        let alice_sent_id = sent_mailbox_id(&pool, alice.id)
            .await
            .expect("sent mailbox query should succeed")
            .expect("sent mailbox should exist");

        let email = insert_email(
            &pool,
            alice.id,
            alice_sent_id,
            "Private",
            "<msg-003@rcmail.local>",
            "",
            "thread-003",
            false,
            DeliveryStatus::Accepted,
        )
        .await
        .expect("email should be inserted");

        let found = find_email_by_id(&pool, alice.id, email.id)
            .await
            .expect("email lookup should succeed");
        assert!(found.is_some());

        let not_found = find_email_by_id(&pool, bob.id, email.id)
            .await
            .expect("email lookup should succeed");
        assert!(not_found.is_none());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn update_delivery_status_transitions_accepted_to_queued(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let sent_id = sent_mailbox_id(&pool, user.id)
            .await
            .expect("sent mailbox query should succeed")
            .expect("sent mailbox should exist");

        let email = insert_email(
            &pool,
            user.id,
            sent_id,
            "Status test",
            "<msg-004@rcmail.local>",
            "",
            "thread-004",
            false,
            DeliveryStatus::Accepted,
        )
        .await
        .expect("email should be inserted");

        let updated = update_delivery_status(&pool, user.id, email.id, DeliveryStatus::Queued)
            .await
            .expect("status update should succeed");
        assert!(updated);

        let loaded = find_email_by_id(&pool, user.id, email.id)
            .await
            .expect("email lookup should succeed")
            .expect("email should exist");
        assert_eq!(loaded.delivery_status, DeliveryStatus::Queued);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn reassign_attachments_links_to_email(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let drafts_id = crate::drafts::drafts_mailbox_id(&pool, user.id)
            .await
            .expect("drafts mailbox query should succeed")
            .expect("drafts mailbox should exist");
        let sent_id = sent_mailbox_id(&pool, user.id)
            .await
            .expect("sent mailbox query should succeed")
            .expect("sent mailbox should exist");

        let draft = crate::drafts::create_draft(&pool, user.id, drafts_id)
            .await
            .expect("draft should be created");

        let object_key =
            crate::attachments::draft_attachment_object_key(user.id, draft.id, "file.txt");
        crate::attachments::insert_attachment(
            &pool,
            user.id,
            draft.id,
            "file.txt",
            "text/plain",
            100,
            &object_key,
        )
        .await
        .expect("attachment should be inserted");

        let email = insert_email(
            &pool,
            user.id,
            sent_id,
            "With attachment",
            "<msg-005@rcmail.local>",
            "",
            "thread-005",
            true,
            DeliveryStatus::Accepted,
        )
        .await
        .expect("email should be inserted");

        let count = reassign_attachments(&pool, user.id, draft.id, email.id)
            .await
            .expect("reassign should succeed");
        assert_eq!(count, 1);

        let attachment_email_id: Option<i64> = sqlx::query_scalar(
            "SELECT email_id FROM attachments WHERE draft_id = $1 AND user_id = $2",
        )
        .bind(draft.id)
        .bind(user.id)
        .fetch_one(&pool)
        .await
        .expect("attachment lookup should succeed");
        assert_eq!(attachment_email_id, Some(email.id));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn list_email_recipients_returns_all_for_email(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let sent_id = sent_mailbox_id(&pool, user.id)
            .await
            .expect("sent mailbox query should succeed")
            .expect("sent mailbox should exist");

        let email = insert_email(
            &pool,
            user.id,
            sent_id,
            "Multi-recipient",
            "<msg-006@rcmail.local>",
            "",
            "thread-006",
            false,
            DeliveryStatus::Accepted,
        )
        .await
        .expect("email should be inserted");

        let recipients = vec![
            ("bob@rcmail.local".to_string(), "to".to_string()),
            ("carol@rcmail.local".to_string(), "to".to_string()),
            ("dave@rcmail.local".to_string(), "bcc".to_string()),
        ];
        insert_email_recipients(&pool, email.id, &recipients)
            .await
            .expect("recipients should be inserted");

        let loaded = list_email_recipients(&pool, email.id)
            .await
            .expect("recipient listing should succeed");
        assert_eq!(loaded.len(), 3);
    }

    async fn seed_user(pool: &PgPool, email: &str) -> db::UserRecord {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");
        db::create_user_with_mailboxes(pool, email, &password_hash, &DEFAULT_MAILBOXES)
            .await
            .expect("seed user should be created")
    }
}
