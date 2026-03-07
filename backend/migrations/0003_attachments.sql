DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'drafts_id_user_id_unique'
    ) THEN
        ALTER TABLE drafts
            ADD CONSTRAINT drafts_id_user_id_unique UNIQUE (id, user_id);
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS attachments (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL,
    draft_id BIGINT NOT NULL,
    file_name TEXT NOT NULL,
    content_type TEXT NOT NULL,
    size_bytes BIGINT NOT NULL CHECK (size_bytes >= 0),
    object_key TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT attachments_draft_owner_fk
        FOREIGN KEY (draft_id, user_id)
        REFERENCES drafts(id, user_id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_attachments_draft_created_at
    ON attachments (draft_id, created_at DESC, id DESC);
