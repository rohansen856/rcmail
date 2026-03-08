CREATE TABLE IF NOT EXISTS emails (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    mailbox_id BIGINT NOT NULL,
    subject TEXT NOT NULL DEFAULT '',
    message_id TEXT NOT NULL DEFAULT '',
    in_reply_to TEXT NOT NULL DEFAULT '',
    thread_id TEXT NOT NULL DEFAULT '',
    has_attachment BOOLEAN NOT NULL DEFAULT FALSE,
    is_read BOOLEAN NOT NULL DEFAULT FALSE,
    is_starred BOOLEAN NOT NULL DEFAULT FALSE,
    delivery_status TEXT NOT NULL DEFAULT 'accepted',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT emails_mailbox_owner_fk
        FOREIGN KEY (mailbox_id, user_id)
        REFERENCES mailboxes(id, user_id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_emails_user_mailbox_created_at
    ON emails (user_id, mailbox_id, created_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS email_recipients (
    id BIGSERIAL PRIMARY KEY,
    email_id BIGINT NOT NULL REFERENCES emails(id) ON DELETE CASCADE,
    recipient TEXT NOT NULL,
    recipient_type TEXT NOT NULL CHECK (recipient_type IN ('to', 'cc', 'bcc'))
);

CREATE INDEX IF NOT EXISTS idx_email_recipients_email_id
    ON email_recipients (email_id);

ALTER TABLE attachments ADD COLUMN IF NOT EXISTS email_id BIGINT REFERENCES emails(id) ON DELETE SET NULL;
