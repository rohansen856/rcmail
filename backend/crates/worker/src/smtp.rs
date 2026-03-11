use std::fmt;

use lettre::transport::smtp::client::Tls;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use tracing::info;

#[derive(Debug)]
pub enum DeliveryError {
    Transient(String),
    Permanent(String),
}

impl fmt::Display for DeliveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transient(msg) => write!(f, "transient: {msg}"),
            Self::Permanent(msg) => write!(f, "permanent: {msg}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SmtpSender {
    host: String,
    port: u16,
}

impl SmtpSender {
    pub fn new(host: &str, port: u16) -> Self {
        Self {
            host: host.to_string(),
            port,
        }
    }

    pub async fn send(&self, message: Message) -> Result<(), DeliveryError> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&self.host)
            .port(self.port)
            .tls(Tls::None)
            .build();

        match transport.send(message).await {
            Ok(response) => {
                info!(code = %response.code(), "SMTP submission succeeded");
                Ok(())
            }
            Err(error) => {
                let error_str = error.to_string();
                // Classify based on SMTP response codes
                if error_str.contains("5.") || error_str.contains("55") || error_str.contains("550") || error_str.contains("553") || error_str.contains("554") {
                    Err(DeliveryError::Permanent(error_str))
                } else {
                    Err(DeliveryError::Transient(error_str))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DeliveryError;

    #[test]
    fn delivery_error_display() {
        let transient = DeliveryError::Transient("connection reset".to_string());
        assert!(transient.to_string().contains("transient"));

        let permanent = DeliveryError::Permanent("mailbox not found".to_string());
        assert!(permanent.to_string().contains("permanent"));
    }
}
