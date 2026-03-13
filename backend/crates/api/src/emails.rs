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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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

// ──── Mailbox listing (cursor-based pagination) ────

/// Summary row for mailbox list view.
#[derive(Debug, Clone, serde::Serialize)]
pub struct EmailSummary {
    pub id: i64,
    pub subject: String,
    pub sender: String,
    pub is_read: bool,
    pub is_starred: bool,
    pub has_attachment: bool,
    pub created_at: String,
}

/// List emails in a mailbox with keyset pagination.
/// `cursor` is `(created_at, id)` from the previous page's last item.
pub async fn list_emails_by_mailbox(
    pool: &PgPool,
    user_id: i64,
    mailbox_id: i64,
    cursor: Option<(String, i64)>,
    limit: i64,
) -> Result<Vec<EmailSummary>, sqlx::Error> {
    let rows: Vec<(i64, String, bool, bool, bool, String, String)> = match cursor {
        Some((cursor_ts, cursor_id)) => {
            sqlx::query_as(
                r#"
                SELECT e.id, e.subject, e.is_read, e.is_starred, e.has_attachment,
                       COALESCE((SELECT r.recipient FROM email_recipients r WHERE r.email_id = e.id AND r.recipient_type = 'from' LIMIT 1), '') AS sender,
                       e.created_at::text
                FROM emails e
                WHERE e.user_id = $1 AND e.mailbox_id = $2
                  AND (e.created_at, e.id) < ($3::timestamptz, $4)
                ORDER BY e.created_at DESC, e.id DESC
                LIMIT $5
                "#,
            )
            .bind(user_id)
            .bind(mailbox_id)
            .bind(&cursor_ts)
            .bind(cursor_id)
            .bind(limit)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query_as(
                r#"
                SELECT e.id, e.subject, e.is_read, e.is_starred, e.has_attachment,
                       COALESCE((SELECT r.recipient FROM email_recipients r WHERE r.email_id = e.id AND r.recipient_type = 'from' LIMIT 1), '') AS sender,
                       e.created_at::text
                FROM emails e
                WHERE e.user_id = $1 AND e.mailbox_id = $2
                ORDER BY e.created_at DESC, e.id DESC
                LIMIT $3
                "#,
            )
            .bind(user_id)
            .bind(mailbox_id)
            .bind(limit)
            .fetch_all(pool)
            .await?
        }
    };

    Ok(rows
        .into_iter()
        .map(|(id, subject, is_read, is_starred, has_attachment, sender, created_at)| {
            EmailSummary {
                id,
                subject,
                sender,
                is_read,
                is_starred,
                has_attachment,
                created_at,
            }
        })
        .collect())
}

// ──── Mailbox counts (per-mailbox) ────

#[derive(Debug, Clone, serde::Serialize)]
pub struct MailboxCounts {
    pub total: i64,
    pub unread: i64,
}

pub async fn mailbox_counts(
    pool: &PgPool,
    user_id: i64,
    mailbox_id: i64,
) -> Result<MailboxCounts, sqlx::Error> {
    let (total, unread): (i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*)::bigint AS total,
            COUNT(*) FILTER (WHERE is_read = FALSE)::bigint AS unread
        FROM emails
        WHERE user_id = $1 AND mailbox_id = $2
        "#,
    )
    .bind(user_id)
    .bind(mailbox_id)
    .fetch_one(pool)
    .await?;

    Ok(MailboxCounts { total, unread })
}

// ──── Flag updates ────

pub async fn update_email_flags(
    pool: &PgPool,
    user_id: i64,
    email_id: i64,
    is_read: Option<bool>,
    is_starred: Option<bool>,
) -> Result<bool, sqlx::Error> {
    // Build dynamic SET clause
    let mut sets = Vec::new();
    let mut params_idx = 2u32; // $1=email_id, $2=user_id

    if is_read.is_some() {
        params_idx += 1;
        sets.push(format!("is_read = ${params_idx}"));
    }
    if is_starred.is_some() {
        params_idx += 1;
        sets.push(format!("is_starred = ${params_idx}"));
    }

    if sets.is_empty() {
        return Ok(false);
    }

    let sql = format!(
        "UPDATE emails SET {} WHERE id = $1 AND user_id = $2",
        sets.join(", ")
    );

    let mut query = sqlx::query(&sql).bind(email_id).bind(user_id);

    if let Some(v) = is_read {
        query = query.bind(v);
    }
    if let Some(v) = is_starred {
        query = query.bind(v);
    }

    query
        .execute(pool)
        .await
        .map(|r| r.rows_affected() > 0)
}

// ──── Mailbox moves (trash/spam with provenance) ────

/// Move email to a target mailbox, storing previous_mailbox_id for restore.
/// previous_mailbox_id is only set on moves TO trash or spam (not on restore).
pub async fn move_to_mailbox(
    pool: &PgPool,
    user_id: i64,
    email_id: i64,
    target_mailbox_id: i64,
    store_provenance: bool,
) -> Result<bool, sqlx::Error> {
    if store_provenance {
        sqlx::query(
            "UPDATE emails SET previous_mailbox_id = mailbox_id, mailbox_id = $1 WHERE id = $2 AND user_id = $3",
        )
        .bind(target_mailbox_id)
        .bind(email_id)
        .bind(user_id)
        .execute(pool)
        .await
        .map(|r| r.rows_affected() > 0)
    } else {
        // Restore: consume provenance (clear previous_mailbox_id)
        sqlx::query(
            "UPDATE emails SET mailbox_id = $1, previous_mailbox_id = NULL WHERE id = $2 AND user_id = $3",
        )
        .bind(target_mailbox_id)
        .bind(email_id)
        .bind(user_id)
        .execute(pool)
        .await
        .map(|r| r.rows_affected() > 0)
    }
}

/// Get previous_mailbox_id for restore operations.
pub async fn get_previous_mailbox_id(
    pool: &PgPool,
    user_id: i64,
    email_id: i64,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT previous_mailbox_id FROM emails WHERE id = $1 AND user_id = $2",
    )
    .bind(email_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map(|opt| opt.flatten())
}

// ──── Thread retrieval ────

/// Deterministic thread grouping:
/// 1. Find the email's References chain root (if References is set)
/// 2. Fall back to In-Reply-To
/// 3. Fall back to Message-ID
/// Returns all emails in the thread, sorted by created_at ASC.
pub async fn thread_by_email(
    pool: &PgPool,
    user_id: i64,
    email_id: i64,
) -> Result<Vec<EmailRecord>, sqlx::Error> {
    // First, get the anchor email
    let anchor = find_email_by_id(pool, user_id, email_id).await?;
    let anchor = match anchor {
        Some(a) => a,
        None => return Ok(vec![]),
    };

    // Determine the thread root identifier
    let thread_root = if !anchor.thread_id.is_empty() {
        // thread_id can hold the root Message-ID for pre-computed threads
        anchor.thread_id.clone()
    } else if !anchor.in_reply_to.is_empty() {
        anchor.in_reply_to.clone()
    } else {
        anchor.message_id.clone()
    };

    if thread_root.is_empty() {
        return Ok(vec![anchor]);
    }

    // Find all messages sharing the same thread root via message_id, in_reply_to, or thread_id
    let rows: Vec<(i64, i64, i64, String, String, String, String, bool, bool, bool, String)> = sqlx::query_as(
        r#"
        SELECT id, user_id, mailbox_id, subject, message_id, in_reply_to, thread_id,
               has_attachment, is_read, is_starred, delivery_status
        FROM emails
        WHERE user_id = $1
          AND (message_id = $2 OR in_reply_to = $2 OR thread_id = $2
               OR message_id = $3 OR in_reply_to = $3 OR thread_id = $3)
        ORDER BY created_at ASC, id ASC
        "#,
    )
    .bind(user_id)
    .bind(&thread_root)
    .bind(&anchor.message_id)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(map_email_record).collect())
}

// ──── Hard delete ────

/// Hard delete an email. SQL cascades handle recipients, labels, and attachments.
/// The caller must also clean up the MongoDB body document.
pub async fn hard_delete_email(
    pool: &PgPool,
    user_id: i64,
    email_id: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query("DELETE FROM emails WHERE id = $1 AND user_id = $2")
        .bind(email_id)
        .bind(user_id)
        .execute(pool)
        .await
        .map(|r| r.rows_affected() > 0)
}

// ──── Label queries ────

#[derive(Debug, Clone, serde::Serialize)]
pub struct LabelRecord {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub color: String,
}

pub async fn create_label(
    pool: &PgPool,
    user_id: i64,
    name: &str,
    color: &str,
) -> Result<LabelRecord, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, String, String)>(
        "INSERT INTO labels (user_id, name, color) VALUES ($1, $2, $3) RETURNING id::bigint, user_id, name, color",
    )
    .bind(user_id)
    .bind(name)
    .bind(color)
    .fetch_one(pool)
    .await
    .map(|(id, user_id, name, color)| LabelRecord { id, user_id, name, color })
}

pub async fn list_labels(pool: &PgPool, user_id: i64) -> Result<Vec<LabelRecord>, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, String, String)>(
        "SELECT id::bigint, user_id, name, color FROM labels WHERE user_id = $1 ORDER BY name",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|(id, user_id, name, color)| LabelRecord { id, user_id, name, color })
            .collect()
    })
}

pub async fn delete_label(pool: &PgPool, user_id: i64, label_id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query("DELETE FROM labels WHERE id = $1 AND user_id = $2")
        .bind(label_id)
        .bind(user_id)
        .execute(pool)
        .await
        .map(|r| r.rows_affected() > 0)
}

/// Assign a label to an email. Checks both email and label ownership.
pub async fn assign_label(
    pool: &PgPool,
    user_id: i64,
    email_id: i64,
    label_id: i64,
) -> Result<bool, sqlx::Error> {
    // Verify both belong to user in a single query
    let valid: Option<(i64,)> = sqlx::query_as(
        r#"
        SELECT 1::bigint FROM emails e
        JOIN labels l ON l.id = $3 AND l.user_id = $2
        WHERE e.id = $1 AND e.user_id = $2
        "#,
    )
    .bind(email_id)
    .bind(user_id)
    .bind(label_id)
    .fetch_optional(pool)
    .await?;

    if valid.is_none() {
        return Ok(false);
    }

    sqlx::query(
        "INSERT INTO email_labels (email_id, label_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(email_id)
    .bind(label_id)
    .execute(pool)
    .await
    .map(|_| true)
}

pub async fn remove_label(
    pool: &PgPool,
    user_id: i64,
    email_id: i64,
    label_id: i64,
) -> Result<bool, sqlx::Error> {
    // Verify ownership then delete
    let result = sqlx::query(
        r#"
        DELETE FROM email_labels
        WHERE email_id = $1 AND label_id = $2
          AND EXISTS (SELECT 1 FROM emails WHERE id = $1 AND user_id = $3)
          AND EXISTS (SELECT 1 FROM labels WHERE id = $2 AND user_id = $3)
        "#,
    )
    .bind(email_id)
    .bind(label_id)
    .bind(user_id)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn list_email_labels(
    pool: &PgPool,
    email_id: i64,
) -> Result<Vec<LabelRecord>, sqlx::Error> {
    sqlx::query_as::<_, (i64, i64, String, String)>(
        r#"
        SELECT l.id::bigint, l.user_id, l.name, l.color
        FROM labels l
        JOIN email_labels el ON el.label_id = l.id
        WHERE el.email_id = $1
        ORDER BY l.name
        "#,
    )
    .bind(email_id)
    .fetch_all(pool)
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|(id, user_id, name, color)| LabelRecord { id, user_id, name, color })
            .collect()
    })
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
