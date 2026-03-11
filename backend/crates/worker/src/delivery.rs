use mongodb::bson::doc;
use mongodb::Database;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tracing::error;

use rcmail_core::queue::SendJob;

use crate::mime_builder::{AttachmentPart, EmailParts};
use crate::smtp::SmtpSender;

pub use crate::smtp::DeliveryError;

/// Context shared across delivery attempts.
pub struct DeliveryContext {
    pub pool: PgPool,
    pub mongo: Database,
    pub smtp: SmtpSender,
    pub mail_domain: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EmailBodyDocument {
    email_id: i64,
    text_body: String,
    html_body: String,
}

/// Execute one delivery attempt for the given job.
pub async fn deliver(ctx: &DeliveryContext, job: &SendJob) -> Result<(), DeliveryError> {
    // 1. Update status to "sending"
    update_status(&ctx.pool, job.email_id, "sending").await;

    // 2. Load email metadata
    let email = load_email(&ctx.pool, job.email_id)
        .await
        .map_err(|e| DeliveryError::Permanent(format!("failed to load email: {e}")))?;

    // 3. Load recipients
    let recipients = load_recipients(&ctx.pool, job.email_id)
        .await
        .map_err(|e| DeliveryError::Permanent(format!("failed to load recipients: {e}")))?;

    // 4. Load email body from MongoDB
    let body = load_email_body(&ctx.mongo, job.email_id)
        .await
        .map_err(|e| DeliveryError::Permanent(format!("failed to load email body: {e}")))?;

    // 5. Load attachments if any
    let attachment_parts = if email.has_attachment {
        load_attachment_parts(&ctx.pool, job.email_id)
            .await
            .map_err(|e| DeliveryError::Transient(format!("failed to load attachments: {e}")))?
    } else {
        vec![]
    };

    // 6. Build MIME message
    let to: Vec<String> = recipients.iter().filter(|r| r.recipient_type == "to").map(|r| r.recipient.clone()).collect();
    let cc: Vec<String> = recipients.iter().filter(|r| r.recipient_type == "cc").map(|r| r.recipient.clone()).collect();
    let bcc: Vec<String> = recipients.iter().filter(|r| r.recipient_type == "bcc").map(|r| r.recipient.clone()).collect();

    let from_email = format!("{}@{}", email.from_local, ctx.mail_domain);

    let parts = EmailParts {
        from_email,
        to,
        cc,
        bcc,
        subject: email.subject,
        message_id: email.message_id,
        text_body: body.text_body,
        html_body: body.html_body,
        attachments: attachment_parts,
    };

    let message = crate::mime_builder::build_mime_message(&parts)
        .map_err(|e| DeliveryError::Permanent(format!("MIME build failed: {e}")))?;

    // 7. Submit via SMTP
    ctx.smtp.send(message).await?;

    // 8. Update status to "sent"
    update_status(&ctx.pool, job.email_id, "sent").await;

    Ok(())
}

pub async fn mark_failed(ctx: &DeliveryContext, job: &SendJob) -> Result<(), String> {
    update_status(&ctx.pool, job.email_id, "failed").await;
    Ok(())
}

// ---- internal helpers ----

struct EmailRow {
    subject: String,
    message_id: String,
    has_attachment: bool,
    from_local: String,
}

struct RecipientRow {
    recipient: String,
    recipient_type: String,
}

async fn load_email(pool: &PgPool, email_id: i64) -> Result<EmailRow, sqlx::Error> {
    let row = sqlx::query_as::<_, (String, String, bool, i64)>(
        r#"
        SELECT e.subject, e.message_id, e.has_attachment, e.user_id
        FROM emails e
        WHERE e.id = $1
        "#,
    )
    .bind(email_id)
    .fetch_one(pool)
    .await?;

    // Look up the user's email to extract the local part
    let user_email: String =
        sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
            .bind(row.3)
            .fetch_one(pool)
            .await?;

    let from_local = user_email
        .split('@')
        .next()
        .unwrap_or("unknown")
        .to_string();

    Ok(EmailRow {
        subject: row.0,
        message_id: row.1,
        has_attachment: row.2,
        from_local,
    })
}

async fn load_recipients(
    pool: &PgPool,
    email_id: i64,
) -> Result<Vec<RecipientRow>, sqlx::Error> {
    sqlx::query_as::<_, (String, String)>(
        "SELECT recipient, recipient_type FROM email_recipients WHERE email_id = $1 ORDER BY id",
    )
    .bind(email_id)
    .fetch_all(pool)
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|(recipient, recipient_type)| RecipientRow {
                recipient,
                recipient_type,
            })
            .collect()
    })
}

async fn load_email_body(
    database: &Database,
    email_id: i64,
) -> Result<EmailBodyDocument, String> {
    let collection = database.collection::<EmailBodyDocument>("email_bodies");
    collection
        .find_one(doc! { "email_id": email_id })
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("email body not found for email_id={email_id}"))
}

async fn load_attachment_parts(
    pool: &PgPool,
    email_id: i64,
) -> Result<Vec<AttachmentPart>, String> {
    // For MVP, we only load metadata. Actual object bytes would require MinIO access.
    // The worker will need a MinIO client added later to fetch the objects.
    // For now, return empty — attachments will be listed but not inlined.
    let _records = sqlx::query_as::<_, (String, String, String)>(
        "SELECT file_name, content_type, object_key FROM attachments WHERE email_id = $1",
    )
    .bind(email_id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    // TODO: fetch actual bytes from MinIO when MinIO client is added to worker
    Ok(vec![])
}

async fn update_status(pool: &PgPool, email_id: i64, status: &str) {
    if let Err(e) = sqlx::query("UPDATE emails SET delivery_status = $1 WHERE id = $2")
        .bind(status)
        .bind(email_id)
        .execute(pool)
        .await
    {
        error!(email_id, status, error = %e, "failed to update delivery status");
    }
}
