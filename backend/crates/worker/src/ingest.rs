use api::attachments::{AttachmentObject, AttachmentObjectStore};
use mongodb::bson::doc;
use mongodb::Database;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tracing::{error, info, warn};

use rcmail_core::queue::{IngestJob, IndexJob, IndexAction, INGEST_QUEUE_KEY, INDEX_QUEUE_KEY};
use rcmail_core::queue::{NotificationEvent, EventType};

use crate::mime_parser;
use crate::spam;
use crate::notifier;

/// Context shared across ingest attempts.
pub struct IngestContext {
    pub pool: PgPool,
    pub mongo: Database,
    pub redis_client: redis::Client,
    pub attachment_store: api::attachments::InMemoryAttachmentObjectStore,
    pub mail_domain: String,
    pub spamc_host: String,
    pub spamc_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EmailBodyDocument {
    email_id: i64,
    text_body: String,
    html_body: String,
}

/// Poll one job from the ingest queue and process it.
/// Returns `true` if a job was processed, `false` if BRPOP timed out.
pub async fn poll_once(
    redis: &redis::Client,
    ctx: &IngestContext,
) -> Result<bool, String> {
    let mut conn = redis
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| format!("redis connection failed: {e}"))?;

    let result: Option<(String, String)> = redis::cmd("BRPOP")
        .arg(INGEST_QUEUE_KEY)
        .arg(5)
        .query_async(&mut conn)
        .await
        .map_err(|e| format!("redis brpop failed: {e}"))?;

    let (_key, payload) = match result {
        Some(pair) => pair,
        None => return Ok(false),
    };

    // Strict JSON validation
    let job: IngestJob = serde_json::from_str(&payload)
        .map_err(|e| format!("ingest job deserialization failed: {e}"))?;

    if job.object_key.is_empty() || job.recipient.is_empty() {
        error!(payload = %payload, "ingest job has empty required fields, dropping");
        return Ok(true);
    }

    info!(
        object_key = %job.object_key,
        recipient = %job.recipient,
        "processing ingest job"
    );

    if let Err(e) = process_ingest(ctx, &job).await {
        error!(
            object_key = %job.object_key,
            recipient = %job.recipient,
            error = %e,
            "ingest processing failed"
        );
    }

    Ok(true)
}

async fn process_ingest(ctx: &IngestContext, job: &IngestJob) -> Result<(), String> {
    // 1. Fetch raw email from MinIO
    let raw_email = ctx
        .attachment_store
        .get(&job.object_key)
        .await
        .map_err(|e| format!("failed to fetch raw email from object store: {e}"))?
        .ok_or_else(|| format!("raw email not found at key: {}", job.object_key))?;

    // 2. SpamAssassin classification
    let spam_result = spam::check_spam(&ctx.spamc_host, ctx.spamc_port, &raw_email.bytes)
        .await
        .map_err(|e| format!("spam check failed: {e}"))?;

    info!(
        is_spam = spam_result.is_spam,
        score = spam_result.score,
        threshold = spam_result.threshold,
        "spam classification complete"
    );

    // 3. Parse MIME
    let parsed = mime_parser::parse_inbound_email(&raw_email.bytes)
        .map_err(|e| format!("MIME parse failed: {e}"))?;

    // 4. Resolve recipient user
    let user = sqlx::query_as::<_, (i64,)>(
        "SELECT id FROM users WHERE email = $1",
    )
    .bind(&job.recipient)
    .fetch_optional(&ctx.pool)
    .await
    .map_err(|e| format!("user lookup failed: {e}"))?;

    let user_id = match user {
        Some((id,)) => id,
        None => {
            warn!(recipient = %job.recipient, "unknown recipient, dropping message");
            return Ok(());
        }
    };

    // 5. Duplicate detection (soft dedupe — log and skip)
    if !parsed.message_id.is_empty() {
        if let Some(existing_id) =
            api::emails::find_email_by_message_id(&ctx.pool, &parsed.message_id)
                .await
                .map_err(|e| format!("duplicate check failed: {e}"))?
        {
            info!(
                message_id = %parsed.message_id,
                existing_email_id = existing_id,
                "duplicate Message-ID detected, skipping"
            );
            return Ok(());
        }
    }

    // 6. Route to inbox or spam
    let mailbox_id = if spam_result.is_spam {
        api::emails::spam_mailbox_id(&ctx.pool, user_id)
            .await
            .map_err(|e| format!("spam mailbox lookup failed: {e}"))?
            .ok_or("spam mailbox not found")?
    } else {
        api::emails::inbox_mailbox_id(&ctx.pool, user_id)
            .await
            .map_err(|e| format!("inbox mailbox lookup failed: {e}"))?
            .ok_or("inbox mailbox not found")?
    };

    // 7. Insert email record
    let has_attachment = !parsed.attachments.is_empty();
    let subject_for_notification = parsed.subject.clone();
    let message_id_display = if parsed.message_id.is_empty() {
        format!("<generated-{}@{}>", uuid::Uuid::new_v4(), ctx.mail_domain)
    } else {
        format!("<{}>", parsed.message_id)
    };

    let email = api::emails::insert_email(
        &ctx.pool,
        user_id,
        mailbox_id,
        &parsed.subject,
        &message_id_display,
        &parsed.in_reply_to,
        "", // thread_id — will be populated by threading logic later
        has_attachment,
        api::emails::DeliveryStatus::Sent, // inbound mail is already delivered
    )
    .await
    .map_err(|e| format!("email insert failed: {e}"))?;

    // 8. Insert recipients
    let mut recipients: Vec<(String, String)> = Vec::new();
    for addr in &parsed.to {
        recipients.push((addr.clone(), "to".to_string()));
    }
    for addr in &parsed.cc {
        recipients.push((addr.clone(), "cc".to_string()));
    }
    for addr in &parsed.bcc {
        recipients.push((addr.clone(), "bcc".to_string()));
    }
    if !parsed.from.is_empty() {
        recipients.push((parsed.from.clone(), "from".to_string()));
    }

    api::emails::insert_email_recipients(&ctx.pool, email.id, &recipients)
        .await
        .map_err(|e| format!("recipient insert failed: {e}"))?;

    // 9. Store body in MongoDB
    let body_doc = EmailBodyDocument {
        email_id: email.id,
        text_body: parsed.text_body,
        html_body: parsed.html_body,
    };
    ctx.mongo
        .collection::<EmailBodyDocument>("email_bodies")
        .insert_one(body_doc)
        .await
        .map_err(|e| format!("email body insert failed: {e}"))?;

    // 10. Store attachments (metadata in Postgres, objects in MinIO)
    for att in &parsed.attachments {
        let object_key = format!(
            "attachments/{}/{}/{}",
            user_id, email.id, att.file_name
        );

        let obj = AttachmentObject {
            bytes: att.bytes.clone(),
            content_type: att.content_type.clone(),
        };
        ctx.attachment_store
            .put(&object_key, obj)
            .await
            .map_err(|e| format!("attachment object store failed: {e}"))?;

        api::attachments::insert_attachment(
            &ctx.pool,
            user_id,
            email.id,
            &att.file_name,
            &att.content_type,
            att.bytes.len() as i64,
            &object_key,
        )
        .await
        .map_err(|e| format!("attachment metadata insert failed: {e}"))?;
    }

    info!(
        email_id = email.id,
        recipient = %job.recipient,
        is_spam = spam_result.is_spam,
        attachments = parsed.attachments.len(),
        "inbound email ingested successfully"
    );

    // ---- After-commit: enqueue index job and publish notification ----
    // All DB writes above have committed. Now emit derived events.

    // Enqueue index job (best-effort — failure here does not break ingestion)
    let index_job = IndexJob {
        email_id: email.id,
        user_id,
        action: IndexAction::Upsert,
    };
    if let Ok(payload) = serde_json::to_string(&index_job) {
        let enqueue_result: Result<(), String> = async {
            let mut conn = ctx.redis_client
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| format!("redis connection failed: {e}"))?;
            redis::cmd("LPUSH")
                .arg(INDEX_QUEUE_KEY)
                .arg(&payload)
                .query_async::<i64>(&mut conn)
                .await
                .map_err(|e| format!("redis lpush failed: {e}"))?;
            Ok(())
        }.await;
        if let Err(e) = enqueue_result {
            error!(error = %e, "failed to enqueue index job (non-fatal)");
        }
    }

    // Publish notification event (best-effort, ephemeral)
    let mailbox_name = if spam_result.is_spam { "spam" } else { "inbox" };
    let event = NotificationEvent {
        user_id,
        event_type: EventType::NewMail,
        payload: serde_json::json!({
            "email_id": email.id,
            "mailbox": mailbox_name,
            "subject": subject_for_notification,
        }),
    };
    notifier::publish_event(&ctx.redis_client, &event).await;

    Ok(())
}
