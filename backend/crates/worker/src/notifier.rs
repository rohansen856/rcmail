use redis::AsyncCommands;
use tracing::{error, info};

use rcmail_core::queue::{notification_channel, NotificationEvent};

/// Best-effort publish a notification event to the per-user Redis pub/sub channel.
/// This is intentionally non-blocking: failures are logged but never propagate
/// upward to break mailbox operations.
pub async fn publish_event(redis: &redis::Client, event: &NotificationEvent) {
    let channel = notification_channel(event.user_id);
    let payload = match serde_json::to_string(event) {
        Ok(p) => p,
        Err(e) => {
            error!(error = %e, "notification event serialization failed");
            return;
        }
    };

    let conn = redis.get_multiplexed_async_connection().await;
    match conn {
        Ok(mut c) => {
            let result: Result<i64, _> = c.publish(&channel, &payload).await;
            match result {
                Ok(receivers) => {
                    info!(
                        channel = %channel,
                        receivers,
                        event_type = ?event.event_type,
                        "notification published"
                    );
                }
                Err(e) => {
                    error!(channel = %channel, error = %e, "notification publish failed");
                }
            }
        }
        Err(e) => {
            error!(error = %e, "redis connection failed for notification publish");
        }
    }
}

#[cfg(test)]
mod tests {
    use rcmail_core::queue::{EventType, NotificationEvent};

    #[test]
    fn notification_event_serializes_cleanly() {
        let event = NotificationEvent {
            user_id: 7,
            event_type: EventType::NewMail,
            payload: serde_json::json!({ "email_id": 99, "subject": "Test" }),
        };

        let json = serde_json::to_string(&event).expect("should serialize");
        assert!(json.contains("NewMail"));
        assert!(json.contains("\"user_id\":7"));
    }
}
