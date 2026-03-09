use std::collections::VecDeque;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SendJob {
    pub job_id: String,
    pub email_id: i64,
    pub user_id: i64,
}

#[async_trait]
pub trait SendQueue: Send + Sync + std::fmt::Debug {
    async fn enqueue(&self, job: SendJob) -> Result<(), String>;
}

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

#[cfg(test)]
mod tests {
    use super::{InMemorySendQueue, SendJob, SendQueue};

    #[actix_web::test]
    async fn in_memory_send_queue_stores_and_retrieves_jobs() {
        let queue = InMemorySendQueue::default();
        let job = SendJob {
            job_id: "job-001".to_string(),
            email_id: 42,
            user_id: 1,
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
