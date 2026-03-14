-- Labels for user-defined email categorization
CREATE TABLE IF NOT EXISTS labels (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT '#6366f1',
    UNIQUE(user_id, name)
);

-- Many-to-many link between emails and labels
CREATE TABLE IF NOT EXISTS email_labels (
    email_id BIGINT NOT NULL REFERENCES emails(id) ON DELETE CASCADE,
    label_id BIGINT NOT NULL REFERENCES labels(id) ON DELETE CASCADE,
    PRIMARY KEY (email_id, label_id)
);

-- Allow 'from' as a valid recipient_type for inbound sender tracking
ALTER TABLE email_recipients DROP CONSTRAINT IF EXISTS email_recipients_recipient_type_check;
ALTER TABLE email_recipients ADD CONSTRAINT email_recipients_recipient_type_check
    CHECK (recipient_type IN ('to', 'cc', 'bcc', 'from'));

-- Track previous mailbox for restore operations (trash/spam → original)
ALTER TABLE emails ADD COLUMN IF NOT EXISTS previous_mailbox_id BIGINT DEFAULT NULL;
