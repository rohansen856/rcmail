use std::collections::VecDeque;

use async_trait::async_trait;
use tokio::sync::RwLock;

pub use rcmail_core::queue::{SendJob, IndexJob, IndexAction, SEND_QUEUE_KEY, INDEX_QUEUE_KEY};

#[async_trait]
pub trait SendQueue: Send + Sync + std::fmt::Debug {
    async fn enqueue(&self, job: SendJob) -> Result<(), String>;
}

#[async_trait]
pub trait IndexQueue: Send + Sync + std::fmt::Debug {
    async fn enqueue(&self, job: IndexJob) -> Result<(), String>;
}

// ---------------------------------------------------------------------------
// In-memory implementation (tests)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct InMemorySendQueue {
    jobs: RwLock<VecDeque<SendJob>>,
}

impl InMemorySendQueue {
    pub async fn jobs(&self) -> Vec<SendJob> {
        self.jobs.read().await.iter().cloned().collect()
    }
}

#[async_trait]
impl SendQueue for InMemorySendQueue {
    async fn enqueue(&self, job: SendJob) -> Result<(), String> {
        self.jobs.write().await.push_back(job);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Redis implementation (production)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct RedisSendQueue {
    client: redis::Client,
}

impl RedisSendQueue {
    pub fn new(client: redis::Client) -> Self {
        Self { client }
    }

    pub async fn connect(redis_url: &str) -> Result<Self, String> {
        let client =
            redis::Client::open(redis_url).map_err(|e| format!("redis connect failed: {e}"))?;
        // Verify connectivity
        let mut conn = client
            .get_multiplexed_async_connection()
            .await
            .map_err(|e| format!("redis connection failed: {e}"))?;
        redis::cmd("PING")
            .query_async::<String>(&mut conn)
            .await
            .map_err(|e| format!("redis ping failed: {e}"))?;
        Ok(Self { client })
    }
}

#[async_trait]
impl SendQueue for RedisSendQueue {
    async fn enqueue(&self, job: SendJob) -> Result<(), String> {
        let payload =
            serde_json::to_string(&job).map_err(|e| format!("job serialization failed: {e}"))?;
        let mut conn = self
            .client
            .get_multiplexed_async_connection()
            .await
            .map_err(|e| format!("redis connection failed: {e}"))?;
        redis::cmd("LPUSH")
            .arg(SEND_QUEUE_KEY)
            .arg(&payload)
            .query_async::<i64>(&mut conn)
            .await
            .map_err(|e| format!("redis lpush failed: {e}"))?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// IndexQueue: In-memory implementation (tests)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct InMemoryIndexQueue {
    jobs: RwLock<VecDeque<IndexJob>>,
}

impl InMemoryIndexQueue {
    pub async fn jobs(&self) -> Vec<IndexJob> {
        self.jobs.read().await.iter().cloned().collect()
    }
}

#[async_trait]
impl IndexQueue for InMemoryIndexQueue {
    async fn enqueue(&self, job: IndexJob) -> Result<(), String> {
        self.jobs.write().await.push_back(job);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// IndexQueue: Redis implementation (production)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct RedisIndexQueue {
    client: redis::Client,
}

impl RedisIndexQueue {
    pub fn new(client: redis::Client) -> Self {
        Self { client }
    }
}

#[async_trait]
impl IndexQueue for RedisIndexQueue {
    async fn enqueue(&self, job: IndexJob) -> Result<(), String> {
        let payload =
            serde_json::to_string(&job).map_err(|e| format!("job serialization failed: {e}"))?;
        let mut conn = self
            .client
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
    }
}

#[cfg(test)]
mod tests {
    use super::{InMemorySendQueue, InMemoryIndexQueue, SendJob, IndexJob, IndexAction, SendQueue, IndexQueue};

    #[actix_web::test]
    async fn in_memory_send_queue_stores_and_retrieves_jobs() {
        let queue = InMemorySendQueue::default();
        let job = SendJob {
            job_id: "job-001".to_string(),
            email_id: 42,
            user_id: 1,
            retry_count: 0,
        };

        queue
            .enqueue(job.clone())
            .await
            .expect("enqueue should succeed");

        let jobs = queue.jobs().await;
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0], job);
    }

    #[actix_web::test]
    async fn in_memory_index_queue_stores_and_retrieves_jobs() {
        let queue = InMemoryIndexQueue::default();
        let job = IndexJob {
            email_id: 10,
            user_id: 1,
            action: IndexAction::Upsert,
        };

        queue
            .enqueue(job.clone())
            .await
            .expect("enqueue should succeed");

        let jobs = queue.jobs().await;
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0], job);
    }
}
