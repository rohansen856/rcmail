DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'mailboxes_id_user_id_unique'
    ) THEN
        ALTER TABLE mailboxes
            ADD CONSTRAINT mailboxes_id_user_id_unique UNIQUE (id, user_id);
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS drafts (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    mailbox_id BIGINT NOT NULL,
    subject TEXT NOT NULL DEFAULT '',
    to_recipients TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    cc_recipients TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    bcc_recipients TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT drafts_mailbox_owner_fk
        FOREIGN KEY (mailbox_id, user_id)
        REFERENCES mailboxes(id, user_id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_drafts_user_updated_at
    ON drafts (user_id, updated_at DESC);
