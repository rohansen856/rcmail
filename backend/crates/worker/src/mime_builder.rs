use std::fmt;

use lettre::message::{
    header::ContentType, Attachment, Mailbox, MultiPart, SinglePart,
};
use lettre::Message;

/// Email data needed to build a MIME message.
pub struct EmailParts {
    pub from_email: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub message_id: String,
    pub text_body: String,
    pub html_body: String,
    pub attachments: Vec<AttachmentPart>,
}

pub struct AttachmentPart {
    pub file_name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub enum MimeError {
    InvalidAddress(String),
    BuildFailed(String),
}

impl fmt::Display for MimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAddress(msg) => write!(f, "invalid address: {msg}"),
            Self::BuildFailed(msg) => write!(f, "MIME build failed: {msg}"),
        }
    }
}

pub fn build_mime_message(parts: &EmailParts) -> Result<Message, MimeError> {
    let from: Mailbox = parts
        .from_email
        .parse()
        .map_err(|e: lettre::address::AddressError| MimeError::InvalidAddress(e.to_string()))?;

    let mut builder = Message::builder()
        .from(from)
        .subject(&parts.subject)
        .message_id(Some(parts.message_id.clone()));

    for addr in &parts.to {
        let mailbox: Mailbox = addr
            .parse()
            .map_err(|e: lettre::address::AddressError| MimeError::InvalidAddress(e.to_string()))?;
        builder = builder.to(mailbox);
    }
    for addr in &parts.cc {
        let mailbox: Mailbox = addr
            .parse()
            .map_err(|e: lettre::address::AddressError| MimeError::InvalidAddress(e.to_string()))?;
        builder = builder.cc(mailbox);
    }
    for addr in &parts.bcc {
        let mailbox: Mailbox = addr
            .parse()
            .map_err(|e: lettre::address::AddressError| MimeError::InvalidAddress(e.to_string()))?;
        builder = builder.bcc(mailbox);
    }

    // Build the body: text + html alternative
    let text_part = SinglePart::builder()
        .header(ContentType::TEXT_PLAIN)
        .body(parts.text_body.clone());

    let html_part = SinglePart::builder()
        .header(ContentType::TEXT_HTML)
        .body(parts.html_body.clone());

    let alternative = MultiPart::alternative()
        .singlepart(text_part)
        .singlepart(html_part);

    if parts.attachments.is_empty() {
        // No attachments: just the alternative body
        builder
            .multipart(alternative)
            .map_err(|e| MimeError::BuildFailed(e.to_string()))
    } else {
        // Mixed: alternative body + attachments
        let mut mixed = MultiPart::mixed().multipart(alternative);

        for att in &parts.attachments {
            let content_type = att
                .content_type
                .parse::<ContentType>()
                .unwrap_or(ContentType::parse("application/octet-stream").unwrap());
            let attachment = Attachment::new(att.file_name.clone())
                .body(att.bytes.clone(), content_type);
            mixed = mixed.singlepart(attachment);
        }

        builder
            .multipart(mixed)
            .map_err(|e| MimeError::BuildFailed(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_plain_text_message() {
        let parts = EmailParts {
            from_email: "alice@rcmail.local".to_string(),
            to: vec!["bob@rcmail.local".to_string()],
            cc: vec![],
            bcc: vec![],
            subject: "Hello".to_string(),
            message_id: "<test-001@rcmail.local>".to_string(),
            text_body: "Hello, Bob!".to_string(),
            html_body: "<p>Hello, Bob!</p>".to_string(),
            attachments: vec![],
        };

        let message = build_mime_message(&parts).expect("should build");
        let bytes = message.formatted();
        let formatted = String::from_utf8_lossy(&bytes);
        assert!(formatted.contains("Hello, Bob!"));
        assert!(formatted.contains("alice@rcmail.local"));
        assert!(formatted.contains("bob@rcmail.local"));
    }

    #[test]
    fn build_multipart_message_with_attachment() {
        let parts = EmailParts {
            from_email: "alice@rcmail.local".to_string(),
            to: vec!["bob@rcmail.local".to_string()],
            cc: vec![],
            bcc: vec![],
            subject: "With attachment".to_string(),
            message_id: "<test-002@rcmail.local>".to_string(),
            text_body: "See attached".to_string(),
            html_body: "<p>See attached</p>".to_string(),
            attachments: vec![AttachmentPart {
                file_name: "report.txt".to_string(),
                content_type: "text/plain".to_string(),
                bytes: b"file content".to_vec(),
            }],
        };

        let message = build_mime_message(&parts).expect("should build");
        let bytes = message.formatted();
        let formatted = String::from_utf8_lossy(&bytes);
        assert!(formatted.contains("See attached"));
        assert!(formatted.contains("report.txt"));
    }
}
