use std::fmt;

use mail_parser::{Address, MimeHeaders, MessageParser};

/// Parsed representation of an inbound email.
#[derive(Debug, Clone)]
pub struct ParsedEmail {
    pub from: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub message_id: String,
    pub in_reply_to: String,
    pub references: String,
    pub text_body: String,
    pub html_body: String,
    pub attachments: Vec<ParsedAttachment>,
}

#[derive(Debug, Clone)]
pub struct ParsedAttachment {
    pub file_name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub enum ParseError {
    InvalidMessage(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMessage(msg) => write!(f, "parse error: {msg}"),
        }
    }
}

/// Parse raw email bytes into a structured `ParsedEmail`.
pub fn parse_inbound_email(raw: &[u8]) -> Result<ParsedEmail, ParseError> {
    let message = MessageParser::default()
        .parse(raw)
        .ok_or_else(|| ParseError::InvalidMessage("failed to parse MIME message".to_string()))?;

    let from = message
        .from()
        .and_then(|addr| extract_first_address(addr))
        .unwrap_or_default();

    let to = message
        .to()
        .map(|addr| extract_all_addresses(addr))
        .unwrap_or_default();

    let cc = message
        .cc()
        .map(|addr| extract_all_addresses(addr))
        .unwrap_or_default();

    let bcc = message
        .bcc()
        .map(|addr| extract_all_addresses(addr))
        .unwrap_or_default();

    let subject = message.subject().unwrap_or("").to_string();

    let message_id = message.message_id().unwrap_or("").to_string();
    let in_reply_to = message.in_reply_to().as_text().unwrap_or("").to_string();
    let references = message.references().as_text().unwrap_or("").to_string();

    let text_body = message
        .body_text(0)
        .map(|s| s.to_string())
        .unwrap_or_default();

    let html_body = message
        .body_html(0)
        .map(|s| s.to_string())
        .unwrap_or_default();

    let mut attachments = Vec::new();
    for part in message.attachments() {
        let file_name = part
            .attachment_name()
            .unwrap_or("unnamed")
            .to_string();
        let content_type = part
            .content_type()
            .map(|ct| {
                if let Some(subtype) = &ct.c_subtype {
                    format!("{}/{}", ct.c_type, subtype)
                } else {
                    ct.c_type.to_string()
                }
            })
            .unwrap_or_else(|| "application/octet-stream".to_string());
        let bytes = part.contents().to_vec();

        attachments.push(ParsedAttachment {
            file_name,
            content_type,
            bytes,
        });
    }

    Ok(ParsedEmail {
        from,
        to,
        cc,
        bcc,
        subject,
        message_id,
        in_reply_to,
        references,
        text_body,
        html_body,
        attachments,
    })
}

fn extract_first_address(address: &Address<'_>) -> Option<String> {
    match address {
        Address::List(addrs) => addrs
            .first()
            .and_then(|a| a.address.as_ref())
            .map(|a| a.to_string()),
        Address::Group(groups) => groups
            .first()
            .and_then(|g| g.addresses.first())
            .and_then(|a| a.address.as_ref())
            .map(|a| a.to_string()),
    }
}

fn extract_all_addresses(address: &Address<'_>) -> Vec<String> {
    match address {
        Address::List(addrs) => addrs
            .iter()
            .filter_map(|a| a.address.as_ref())
            .map(|a| a.to_string())
            .collect(),
        Address::Group(groups) => groups
            .iter()
            .flat_map(|g| g.addresses.iter())
            .filter_map(|a| a.address.as_ref())
            .map(|a| a.to_string())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_text_email() {
        let raw = b"From: alice@rcmail.local\r\n\
            To: bob@rcmail.local\r\n\
            Subject: Hello\r\n\
            Message-ID: <test-001@rcmail.local>\r\n\
            \r\n\
            Hello, Bob!\r\n";

        let parsed = parse_inbound_email(raw).expect("should parse");
        assert_eq!(parsed.from, "alice@rcmail.local");
        assert_eq!(parsed.to, vec!["bob@rcmail.local"]);
        assert_eq!(parsed.subject, "Hello");
        assert_eq!(parsed.message_id, "test-001@rcmail.local");
        assert!(parsed.text_body.contains("Hello, Bob!"));
        assert!(parsed.attachments.is_empty());
    }

    #[test]
    fn parse_multipart_with_attachment() {
        let raw = b"From: alice@rcmail.local\r\n\
            To: bob@rcmail.local\r\n\
            Subject: With file\r\n\
            Message-ID: <test-002@rcmail.local>\r\n\
            MIME-Version: 1.0\r\n\
            Content-Type: multipart/mixed; boundary=\"boundary1\"\r\n\
            \r\n\
            --boundary1\r\n\
            Content-Type: text/plain\r\n\
            \r\n\
            See attached.\r\n\
            --boundary1\r\n\
            Content-Type: application/octet-stream\r\n\
            Content-Disposition: attachment; filename=\"data.bin\"\r\n\
            \r\n\
            binarydata\r\n\
            --boundary1--\r\n";

        let parsed = parse_inbound_email(raw).expect("should parse");
        assert_eq!(parsed.subject, "With file");
        assert!(parsed.text_body.contains("See attached"));
        assert_eq!(parsed.attachments.len(), 1);
        assert_eq!(parsed.attachments[0].file_name, "data.bin");
    }
}
