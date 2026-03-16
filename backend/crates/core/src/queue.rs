use serde::{Deserialize, Serialize};

pub const SEND_QUEUE_KEY: &str = "email_send_queue";
pub const INGEST_QUEUE_KEY: &str = "email_ingest_queue";
pub const INDEX_QUEUE_KEY: &str = "email_index_queue";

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IndexJob {
    pub email_id: i64,
    pub user_id: i64,
    pub action: IndexAction,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum IndexAction {
    Upsert,
    Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NotificationEvent {
    pub user_id: i64,
    pub event_type: EventType,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EventType {
    NewMail,
    MailStatusChanged,
    MailboxCountsChanged,
}

/// Returns the Redis pub/sub channel name for a given user.
pub fn notification_channel(user_id: i64) -> String {
    format!("user_notifications:{user_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn index_job_serialization_round_trip() {
        let job = IndexJob {
            email_id: 10,
            user_id: 1,
            action: IndexAction::Upsert,
        };

        let json = serde_json::to_string(&job).expect("should serialize");
        let deserialized: IndexJob = serde_json::from_str(&json).expect("should deserialize");
        assert_eq!(job, deserialized);
    }

    #[test]
    fn notification_event_serialization_round_trip() {
        let event = NotificationEvent {
            user_id: 5,
            event_type: EventType::NewMail,
            payload: serde_json::json!({ "email_id": 42, "subject": "Hello" }),
        };

        let json = serde_json::to_string(&event).expect("should serialize");
        let deserialized: NotificationEvent =
            serde_json::from_str(&json).expect("should deserialize");
        assert_eq!(event, deserialized);
    }

    #[test]
    fn notification_channel_formats_correctly() {
        assert_eq!(notification_channel(42), "user_notifications:42");
    }
}
