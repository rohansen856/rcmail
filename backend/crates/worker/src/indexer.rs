use mongodb::Database;
use serde::Serialize;
use sqlx::PgPool;
use tracing::{error, info, warn};

use rcmail_core::queue::{IndexAction, IndexJob, INDEX_QUEUE_KEY};

/// Context shared across indexer attempts.
pub struct IndexerContext {
    pub pool: PgPool,
    pub mongo: Database,
    pub es_url: String,
}

/// The Elasticsearch document schema for an indexed email.
#[derive(Debug, Clone, Serialize)]
struct EsEmailDocument {
    email_id: i64,
    user_id: i64,
    mailbox_id: i64,
    subject: String,
    snippet: String,
    from: String,
    to: Vec<String>,
    cc: Vec<String>,
    text_body: String,
    html_body: String,
    labels: Vec<String>,
    message_id: String,
    in_reply_to: String,
    references: Vec<String>,
    thread_root_id: String,
    is_read: bool,
    is_starred: bool,
    is_spam: bool,
    has_attachment: bool,
    created_at: String,
}

const MAX_RETRIES: u32 = 3;
const ES_INDEX: &str = "emails";

/// Creates the `emails` index with an appropriate mapping if it does not already exist.
/// Idempotent — safe to call on every startup.
pub async fn ensure_index(es_url: &str) {
    let client = reqwest::Client::new();
    let url = format!("{es_url}/{ES_INDEX}");

    // Check if index exists
    match client.head(&url).send().await {
        Ok(resp) if resp.status().is_success() => {
            info!(index = ES_INDEX, "elasticsearch index already exists");
            return;
        }
        Ok(_) => {} // 404 — need to create
        Err(e) => {
            warn!(error = %e, "elasticsearch health check failed, skipping index creation");
            return;
        }
    }

    let mapping = serde_json::json!({
        "mappings": {
            "properties": {
                "email_id": { "type": "long" },
                "user_id": { "type": "long" },
                "mailbox_id": { "type": "long" },
                "subject": { "type": "text" },
                "snippet": { "type": "text" },
                "from": { "type": "text", "fields": { "keyword": { "type": "keyword" } } },
                "to": { "type": "text", "fields": { "keyword": { "type": "keyword" } } },
                "cc": { "type": "text", "fields": { "keyword": { "type": "keyword" } } },
                "text_body": { "type": "text" },
                "html_body": { "type": "text" },
                "labels": { "type": "keyword" },
                "message_id": { "type": "keyword" },
                "in_reply_to": { "type": "keyword" },
                "references": { "type": "keyword" },
                "thread_root_id": { "type": "keyword" },
                "is_read": { "type": "boolean" },
                "is_starred": { "type": "boolean" },
                "is_spam": { "type": "boolean" },
                "has_attachment": { "type": "boolean" },
                "created_at": { "type": "date" }
            }
        }
    });

    match client.put(&url).json(&mapping).send().await {
        Ok(resp) if resp.status().is_success() => {
            info!(index = ES_INDEX, "elasticsearch index created");
        }
        Ok(resp) => {
            let body = resp.text().await.unwrap_or_default();
            warn!(index = ES_INDEX, response = %body, "elasticsearch index creation returned non-success");
        }
        Err(e) => {
            warn!(error = %e, "elasticsearch index creation failed, search will be unavailable");
        }
    }
}

/// Poll one job from the index queue and process it.
/// Returns `true` if a job was processed, `false` if BRPOP timed out.
pub async fn poll_once(
    redis: &redis::Client,
    ctx: &IndexerContext,
) -> Result<bool, String> {
    let mut conn = redis
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| format!("redis connection failed: {e}"))?;

    let result: Option<(String, String)> = redis::cmd("BRPOP")
        .arg(INDEX_QUEUE_KEY)
        .arg(5)
        .query_async(&mut conn)
        .await
        .map_err(|e| format!("redis brpop failed: {e}"))?;

    let (_key, payload) = match result {
        Some(pair) => pair,
        None => return Ok(false),
    };

    let job: IndexJob = serde_json::from_str(&payload)
        .map_err(|e| format!("index job deserialization failed: {e}"))?;

    info!(
        email_id = job.email_id,
        user_id = job.user_id,
        action = ?job.action,
        "processing index job"
    );

    if let Err(e) = process_index(ctx, &job).await {
        error!(
            email_id = job.email_id,
            error = %e,
            "index processing failed (non-fatal)"
        );
    }

    Ok(true)
}

/// Process a single index job with retry/backoff.
async fn process_index(ctx: &IndexerContext, job: &IndexJob) -> Result<(), String> {
    let client = reqwest::Client::new();

    for attempt in 0..MAX_RETRIES {
        let result = match job.action {
            IndexAction::Upsert => upsert_document(&client, ctx, job).await,
            IndexAction::Delete => delete_document(&client, ctx, job).await,
        };

        match result {
            Ok(()) => return Ok(()),
            Err(e) => {
                if attempt + 1 < MAX_RETRIES {
                    let delay = std::time::Duration::from_millis(500 * 2u64.pow(attempt));
                    warn!(
                        email_id = job.email_id,
                        attempt = attempt + 1,
                        delay_ms = delay.as_millis() as u64,
                        error = %e,
                        "index attempt failed, retrying"
                    );
                    tokio::time::sleep(delay).await;
                } else {
                    return Err(format!("all {MAX_RETRIES} attempts failed: {e}"));
                }
            }
        }
    }

    Ok(())
}

async fn upsert_document(
    client: &reqwest::Client,
    ctx: &IndexerContext,
    job: &IndexJob,
) -> Result<(), String> {
    // Load email metadata from Postgres
    let row = sqlx::query_as::<_, (
        i64, i64, String, String, bool, bool, bool,
        String, String, String,
    )>(
        r#"
        SELECT
            e.mailbox_id,
            e.user_id,
            e.subject,
            COALESCE(e.message_id, '') as message_id,
            e.is_read,
            e.is_starred,
            e.has_attachment,
            COALESCE(e.in_reply_to, '') as in_reply_to,
            COALESCE(e.references, '') as "references",
            e.created_at::text as created_at
        FROM emails e
        WHERE e.id = $1 AND e.user_id = $2
        "#,
    )
    .bind(job.email_id)
    .bind(job.user_id)
    .fetch_optional(&ctx.pool)
    .await
    .map_err(|e| format!("postgres load failed: {e}"))?;

    let row = match row {
        Some(r) => r,
        None => {
            info!(email_id = job.email_id, "email not found in postgres, skipping index upsert");
            return Ok(());
        }
    };

    let (mailbox_id, _user_id, subject, message_id, is_read, is_starred, has_attachment,
         in_reply_to, references_str, created_at) = row;

    // Check if mailbox is spam
    let is_spam: bool = sqlx::query_scalar::<_, bool>(
        "SELECT name = 'spam' FROM mailboxes WHERE id = $1",
    )
    .bind(mailbox_id)
    .fetch_optional(&ctx.pool)
    .await
    .map_err(|e| format!("mailbox check failed: {e}"))?
    .unwrap_or(false);

    // Load recipients
    let recipients = sqlx::query_as::<_, (String, String)>(
        "SELECT address, recipient_type FROM email_recipients WHERE email_id = $1",
    )
    .bind(job.email_id)
    .fetch_all(&ctx.pool)
    .await
    .map_err(|e| format!("recipients load failed: {e}"))?;

    let mut from = String::new();
    let mut to = Vec::new();
    let mut cc = Vec::new();
    for (addr, rtype) in &recipients {
        match rtype.as_str() {
            "from" => from = addr.clone(),
            "to" => to.push(addr.clone()),
            "cc" => cc.push(addr.clone()),
            _ => {}
        }
    }

    // Load labels
    let labels: Vec<String> = sqlx::query_scalar::<_, String>(
        "SELECT l.name FROM labels l JOIN email_labels el ON el.label_id = l.id WHERE el.email_id = $1",
    )
    .bind(job.email_id)
    .fetch_all(&ctx.pool)
    .await
    .map_err(|e| format!("labels load failed: {e}"))?;

    // Load body from MongoDB
    let body_doc = ctx
        .mongo
        .collection::<mongodb::bson::Document>("email_bodies")
        .find_one(mongodb::bson::doc! { "email_id": job.email_id })
        .await
        .map_err(|e| format!("mongodb body load failed: {e}"))?;

    let (text_body, html_body) = match body_doc {
        Some(doc) => (
            doc.get_str("text_body").unwrap_or("").to_string(),
            doc.get_str("html_body").unwrap_or("").to_string(),
        ),
        None => (String::new(), String::new()),
    };

    // Build snippet (first 200 chars of text_body)
    let snippet = text_body.chars().take(200).collect::<String>();

    // Parse references into vec
    let references: Vec<String> = if references_str.is_empty() {
        Vec::new()
    } else {
        references_str.split_whitespace().map(|s| s.to_string()).collect()
    };

    // Derive thread_root_id from the first reference or the message_id itself
    let thread_root_id = references.first().cloned().unwrap_or_else(|| message_id.clone());

    let doc = EsEmailDocument {
        email_id: job.email_id,
        user_id: job.user_id,
        mailbox_id,
        subject,
        snippet,
        from,
        to,
        cc,
        text_body,
        html_body,
        labels,
        message_id,
        in_reply_to,
        references,
        thread_root_id,
        is_read,
        is_starred,
        is_spam,
        has_attachment,
        created_at,
    };

    let url = format!("{}/{ES_INDEX}/_doc/{}", ctx.es_url, job.email_id);
    let resp = client
        .put(&url)
        .json(&doc)
        .send()
        .await
        .map_err(|e| format!("es put failed: {e}"))?;

    if resp.status().is_success() || resp.status().as_u16() == 201 {
        info!(email_id = job.email_id, "document indexed");
        Ok(())
    } else {
        let body = resp.text().await.unwrap_or_default();
        Err(format!("es upsert returned {body}"))
    }
}

async fn delete_document(
    client: &reqwest::Client,
    ctx: &IndexerContext,
    job: &IndexJob,
) -> Result<(), String> {
    let url = format!("{}/{ES_INDEX}/_doc/{}", ctx.es_url, job.email_id);
    let resp = client
        .delete(&url)
        .send()
        .await
        .map_err(|e| format!("es delete failed: {e}"))?;

    // 404 is fine — document already gone (idempotent)
    if resp.status().is_success() || resp.status().as_u16() == 404 {
        info!(email_id = job.email_id, "document deleted from index");
        Ok(())
    } else {
        let body = resp.text().await.unwrap_or_default();
        Err(format!("es delete returned {body}"))
    }
}
