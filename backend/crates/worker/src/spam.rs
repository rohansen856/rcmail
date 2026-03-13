use std::fmt;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing::debug;

/// Result of a SpamAssassin classification.
#[derive(Debug, Clone)]
pub struct SpamResult {
    pub is_spam: bool,
    pub score: f64,
    pub threshold: f64,
}

#[derive(Debug)]
pub enum SpamCheckError {
    Connection(String),
    Protocol(String),
}

impl fmt::Display for SpamCheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connection(msg) => write!(f, "spamd connection error: {msg}"),
            Self::Protocol(msg) => write!(f, "spamd protocol error: {msg}"),
        }
    }
}

/// Check an email against SpamAssassin's spamd daemon using the CHECK command.
///
/// Implements the spamd wire protocol: sends the message to spamd over TCP,
/// and parses the `Spam:` response header for True/False, score, and threshold.
pub async fn check_spam(
    host: &str,
    port: u16,
    raw_email: &[u8],
) -> Result<SpamResult, SpamCheckError> {
    let addr = format!("{host}:{port}");
    let mut stream = TcpStream::connect(&addr)
        .await
        .map_err(|e| SpamCheckError::Connection(e.to_string()))?;

    // spamd CHECK request
    let header = format!(
        "CHECK SPAMC/1.5\r\nContent-length: {}\r\n\r\n",
        raw_email.len()
    );

    stream
        .write_all(header.as_bytes())
        .await
        .map_err(|e| SpamCheckError::Connection(e.to_string()))?;
    stream
        .write_all(raw_email)
        .await
        .map_err(|e| SpamCheckError::Connection(e.to_string()))?;
    stream
        .shutdown()
        .await
        .map_err(|e| SpamCheckError::Connection(e.to_string()))?;

    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .await
        .map_err(|e| SpamCheckError::Connection(e.to_string()))?;

    debug!(response = %response, "spamd response");

    parse_spamd_response(&response)
}

/// Parse a spamd CHECK response to extract spam status, score, and threshold.
///
/// Example response:
/// ```text
/// SPAMD/1.1 0 EX_OK
/// Spam: True ; 15.0 / 5.0
/// ```
pub fn parse_spamd_response(response: &str) -> Result<SpamResult, SpamCheckError> {
    for line in response.lines() {
        let trimmed = line.trim();
        if let Some(spam_part) = trimmed.strip_prefix("Spam:") {
            let spam_part = spam_part.trim();
            // Format: "True ; 15.0 / 5.0" or "False ; 1.2 / 5.0"
            let parts: Vec<&str> = spam_part.splitn(2, ';').collect();
            if parts.len() != 2 {
                return Err(SpamCheckError::Protocol(format!(
                    "unexpected Spam header format: {trimmed}"
                )));
            }

            let is_spam = parts[0].trim().eq_ignore_ascii_case("true");

            let score_parts: Vec<&str> = parts[1].trim().splitn(2, '/').collect();
            if score_parts.len() != 2 {
                return Err(SpamCheckError::Protocol(format!(
                    "unexpected score format: {trimmed}"
                )));
            }

            let score: f64 = score_parts[0]
                .trim()
                .parse()
                .map_err(|_| SpamCheckError::Protocol(format!("invalid score: {}", score_parts[0])))?;
            let threshold: f64 = score_parts[1]
                .trim()
                .parse()
                .map_err(|_| SpamCheckError::Protocol(format!("invalid threshold: {}", score_parts[1])))?;

            return Ok(SpamResult {
                is_spam,
                score,
                threshold,
            });
        }
    }

    Err(SpamCheckError::Protocol(
        "no Spam: header found in spamd response".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::parse_spamd_response;

    #[test]
    fn parse_spam_true_response() {
        let response = "SPAMD/1.1 0 EX_OK\r\nSpam: True ; 15.0 / 5.0\r\n\r\n";
        let result = parse_spamd_response(response).expect("should parse");
        assert!(result.is_spam);
        assert!((result.score - 15.0).abs() < f64::EPSILON);
        assert!((result.threshold - 5.0).abs() < f64::EPSILON);
    }

    #[test]
    fn parse_spam_false_response() {
        let response = "SPAMD/1.1 0 EX_OK\r\nSpam: False ; 1.2 / 5.0\r\n\r\n";
        let result = parse_spamd_response(response).expect("should parse");
        assert!(!result.is_spam);
        assert!((result.score - 1.2).abs() < f64::EPSILON);
    }

    #[test]
    fn missing_spam_header_returns_error() {
        let response = "SPAMD/1.1 0 EX_OK\r\n\r\n";
        assert!(parse_spamd_response(response).is_err());
    }
}
