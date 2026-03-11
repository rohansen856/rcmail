use serde::{Deserialize, Serialize};

pub const SEND_QUEUE_KEY: &str = "email_send_queue";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SendJob {
    pub job_id: String,
    pub email_id: i64,
    pub user_id: i64,
    pub retry_count: u32,
}

#[cfg(test)]
mod tests {
    use super::SendJob;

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
}
