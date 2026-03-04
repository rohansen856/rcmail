#!/bin/sh
set -eu

ELASTICSEARCH_URL="${ELASTICSEARCH_URL:-http://elasticsearch:9200}"
INDEX_NAME="${INDEX_NAME:-rcmail-emails}"

until curl -fsS "$ELASTICSEARCH_URL" >/dev/null 2>&1; do
  sleep 2
done

curl -fsS -X PUT "${ELASTICSEARCH_URL}/${INDEX_NAME}" \
  -H "Content-Type: application/json" \
  -d '{
    "mappings": {
      "properties": {
        "message_id": { "type": "keyword" },
        "thread_id": { "type": "keyword" },
        "mailbox": { "type": "keyword" },
        "subject": { "type": "text" },
        "sender": { "type": "keyword" },
        "recipients": { "type": "keyword" },
        "labels": { "type": "keyword" },
        "body": { "type": "text" },
        "has_attachment": { "type": "boolean" },
        "created_at": { "type": "date" }
      }
    }
  }' || true

