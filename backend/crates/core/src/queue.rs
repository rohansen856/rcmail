use serde::{Deserialize, Serialize};

pub const SEND_QUEUE_KEY: &str = "email_send_queue";
pub const INGEST_QUEUE_KEY: &str = "email_ingest_queue";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SendJob {
    pub job_id: String,
    pub email_id: i64,
    pub user_id: i64,
    pub retry_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IngestJob {
    pub object_key: String,
    pub recipient: String,
}

#[cfg(test)]
mod tests {
    use super::{IngestJob, SendJob};

    #[test]
    fn send_job_serialization_round_trip() {
        let job = SendJob {
            job_id: "job-001".to_string(),
            email_id: 42,
            user_id: 1,
            retry_count: 0,
        };

        let json = serde_json::to_string(&job).expect("should serialize");
        let deserialized: SendJob = serde_json::from_str(&json).expect("should deserialize");
        assert_eq!(job, deserialized);
    }

    #[test]
    fn ingest_job_serialization_round_trip() {
        let job = IngestJob {
            object_key: "inbound/1234-5678-alice".to_string(),
            recipient: "alice@rcmail.local".to_string(),
        };

        let json = serde_json::to_string(&job).expect("should serialize");
        let deserialized: IngestJob = serde_json::from_str(&json).expect("should deserialize");
        assert_eq!(job, deserialized);
    }
}
