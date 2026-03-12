#!/bin/sh
# rcmail-ingest.sh — Postfix pipe transport handler.
# Reads raw email from stdin, uploads to MinIO, enqueues a pointer in Redis.
# Idempotent: cleans up MinIO object if Redis enqueue fails.
set -e

RECIPIENT="$1"
# Sanitize recipient for safe object key (alphanumeric, dots, hyphens only)
SAFE_RECIPIENT=$(echo "$RECIPIENT" | sed 's/[^a-zA-Z0-9.\-]/_/g')
MSG_KEY="inbound/$(date +%s%N)-$$-${SAFE_RECIPIENT}"
TMPFILE=$(mktemp)
trap 'rm -f "$TMPFILE"' EXIT

# Save raw email from stdin
cat > "$TMPFILE"

# Upload raw email to MinIO ingest bucket
mc cp "$TMPFILE" "local/ingest/${MSG_KEY}" >/dev/null 2>&1

# Enqueue pointer in Redis; delete MinIO object on failure
if ! redis-cli -h redis -p 6379 LPUSH email_ingest_queue \
  "{\"object_key\":\"ingest/${MSG_KEY}\",\"recipient\":\"${RECIPIENT}\"}" >/dev/null 2>&1; then
  mc rm "local/ingest/${MSG_KEY}" >/dev/null 2>&1 || true
  exit 1
fi
