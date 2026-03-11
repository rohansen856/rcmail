use tracing::{error, info, warn};

use rcmail_core::queue::{SendJob, SEND_QUEUE_KEY};

use crate::delivery::{self, DeliveryContext};

const MAX_RETRIES: u32 = 5;

/// Blocking-pop one job from the Redis send queue and process it.
/// Returns `true` if a job was processed, `false` if the pop timed out.
pub async fn poll_once(
    redis: &redis::Client,
    ctx: &DeliveryContext,
) -> Result<bool, String> {
    let mut conn = redis
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| format!("redis connection failed: {e}"))?;

    // BRPOP with 5-second timeout
    let result: Option<(String, String)> = redis::cmd("BRPOP")
        .arg(SEND_QUEUE_KEY)
        .arg(5)
        .query_async(&mut conn)
        .await
        .map_err(|e| format!("redis brpop failed: {e}"))?;

    let (_key, payload) = match result {
        Some(pair) => pair,
        None => return Ok(false),
    };

    let job: SendJob = serde_json::from_str(&payload)
        .map_err(|e| format!("job deserialization failed: {e}"))?;

    info!(
        job_id = %job.job_id,
        email_id = job.email_id,
        retry = job.retry_count,
        "processing send job"
    );

    match delivery::deliver(ctx, &job).await {
        Ok(()) => {
            info!(job_id = %job.job_id, email_id = job.email_id, "delivery succeeded");
        }
        Err(delivery::DeliveryError::Transient(msg)) => {
            warn!(
                job_id = %job.job_id,
                email_id = job.email_id,
                error = %msg,
                "transient delivery failure"
            );
            if job.retry_count < MAX_RETRIES {
                requeue(&mut conn, &job).await;
            } else {
                error!(
                    job_id = %job.job_id,
                    email_id = job.email_id,
                    "max retries reached, marking as failed"
                );
                let _ = delivery::mark_failed(ctx, &job).await;
            }
        }
        Err(delivery::DeliveryError::Permanent(msg)) => {
            error!(
                job_id = %job.job_id,
                email_id = job.email_id,
                error = %msg,
                "permanent delivery failure"
            );
            let _ = delivery::mark_failed(ctx, &job).await;
        }
    }

    Ok(true)
}

async fn requeue(
    conn: &mut redis::aio::MultiplexedConnection,
    job: &SendJob,
) {
    let retried = SendJob {
        job_id: job.job_id.clone(),
        email_id: job.email_id,
        user_id: job.user_id,
        retry_count: job.retry_count + 1,
    };
    match serde_json::to_string(&retried) {
        Ok(payload) => {
            let result: Result<i64, _> = redis::cmd("LPUSH")
                .arg(SEND_QUEUE_KEY)
                .arg(&payload)
                .query_async(conn)
                .await;
            if let Err(e) = result {
                error!(job_id = %job.job_id, error = %e, "failed to requeue job");
            }
        }
        Err(e) => {
            error!(job_id = %job.job_id, error = %e, "failed to serialize retried job");
        }
    }
}
