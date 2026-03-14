# Backend

This directory contains the current backend implementation for RCMail.

## Current Backend Scope

Implemented:

- `rcmail-core`
  - config loading
  - telemetry bootstrap
  - password hashing and token primitives
- `api`
  - root, health, and readiness routes
  - auth routes
  - mailbox provisioning on registration
  - draft storage and draft CRUD routes
  - attachment upload, download, and delete routes
  - send acceptance route with sent-mailbox copy and Redis queue enqueue
  - mailbox retrieval (pagination, counts)
  - email details, threads, and state transitions (read/star/trash/spam)
  - custom label management
- `worker`
  - Redis consumer for outbound email delivery
  - MIME assembly and SMTP submission to Postfix
  - delivery status tracking and retry logic
  - inbound email ingestion (MIME parsing, spam classification, persistence)
- SQL migrations
  - `users`
  - `mailboxes`
  - `refresh_sessions`
  - `drafts`
  - `attachments`
  - `emails` and `email_recipients`
  - `labels` and `email_labels`

Deferred:

- search indexing
- realtime notifications

## Crates

```text
crates/core    Shared config, telemetry, auth primitives
crates/api     HTTP API, Postgres repositories, draft/attachment/send routes
crates/worker  Outbound delivery + inbound ingestion worker (Redis, MIME, SMTP, spamd)
migrations/    SQL migrations
```

## Runtime Behavior

### API

The API binary in [crates/api/src/main.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/main.rs):

- loads environment config
- connects to Postgres
- runs migrations
- connects to MongoDB
- starts the Actix HTTP server

Readiness currently requires:

- Postgres query success
- MongoDB ping success

### Worker

The worker binary in [crates/worker/src/main.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/worker/src/main.rs):

- connects to Postgres, MongoDB, Redis, and Postfix (SMTP)
- runs migrations
- enters a consumer loop (`BRPOP` on `email_send_queue`)
- for each job: loads email metadata + body, builds a MIME message, submits via SMTP
- tracks delivery status (`accepted` → `queued` → `sending` → `sent`/`failed`)
- retries transient failures up to 5 times with requeue

### Inbound Ingestion

The worker also consumes inbound mail from `email_ingest_queue`:

- Postfix delivers local mail via a pipe transport to `rcmail-ingest.sh`
- the script stores raw email in MinIO and enqueues a lightweight pointer in Redis
- the worker fetches the raw message, classifies it via SpamAssassin (spamd protocol)
- parses MIME headers, body, and attachments using `mail-parser`
- resolves the recipient user and routes to inbox or spam mailbox
- persists metadata in Postgres, body in MongoDB, attachments in MinIO
- detects duplicate Message-IDs (soft dedupe: log and skip)

## Implemented Routes

### Infrastructure

- `GET /`
- `GET /health`
- `GET /ready`

### Auth

- `POST /auth/register`
- `POST /auth/login`
- `POST /auth/refresh`
- `POST /auth/logout`
- `GET /auth/me`

Current auth behavior:

- registration is limited to the configured mail domain
- passwords must be at least 8 characters
- passwords are hashed with Argon2
- access and refresh tokens are JWTs
- refresh sessions are stored in Postgres
- logout revokes the refresh session
- user creation provisions `inbox`, `sent`, `drafts`, `spam`, and `trash`

### Drafts

- `POST /drafts`
- `GET /drafts`
- `GET /drafts/{draft_id}`
- `PATCH /drafts/{draft_id}`
- `DELETE /drafts/{draft_id}`

Current draft behavior:

- metadata is stored in Postgres
- body content is stored through the draft body store abstraction
- runtime uses MongoDB-backed draft body storage
- tests use an in-memory draft body store to keep route tests deterministic
- metadata and body updates support autosave-style partial patching

### Attachments

- `POST /drafts/{draft_id}/attachments`
- `GET /drafts/{draft_id}/attachments`
- `GET /attachments/{attachment_id}`
- `DELETE /attachments/{attachment_id}`

Current attachment behavior:

- files are stored in MinIO with per-user/draft namespaced object keys
- metadata is tracked in Postgres
- ownership is enforced on all operations
- runtime uses MinIO-backed storage; tests use an in-memory object store

### Send

- `POST /drafts/{draft_id}/send`

Current send behavior:

- validates at least one to-recipient and a non-empty subject
- creates an email record in the `sent` mailbox with `delivery_status = accepted`
- copies the draft body to an `email_bodies` MongoDB collection
- reassigns attachments from the draft to the email
- deletes the source draft
- enqueues an outbound delivery job via the send queue abstraction
- runtime will use a Redis-backed queue; tests use an in-memory queue

### Mailboxes & Emails

- `GET /mailboxes/{name}/emails`
- `GET /mailboxes/{name}/counts`
- `GET /emails/{id}`
- `GET /emails/{id}/thread`
- `PATCH /emails/{id}`
- `POST /emails/{id}/trash`
- `POST /emails/{id}/restore`
- `POST /emails/{id}/spam`
- `POST /emails/{id}/unspam`
- `DELETE /emails/{id}`

Current mailbox/email behavior:

- lists return paginated email lists sorted by latest incoming
- mailbox counts return total and unread email counters
- email bodies are fetched from MongoDB upon retrieval
- thread fetching aggregates emails by `Message-ID`, `In-Reply-To`, and `References` headers
- state transitions apply folder movement (trash, spam) and read/unread flags
- hard delete performs cascade deletes on SQL metadata and drops MongoDB body content

### Labels

- `POST /labels`
- `GET /labels`
- `DELETE /labels/{id}`
- `POST /emails/{email_id}/labels/{label_id}`
- `DELETE /emails/{email_id}/labels/{label_id}`

Current label behavior:

- labels are custom, user-defined entities with colors
- assignment applies exclusively to the user's own emails

## Storage Split

- Postgres:
  - users
  - mailboxes
  - refresh sessions
  - draft metadata
  - attachment metadata
  - email metadata and recipients
  - labels and email-to-label mappings
- MongoDB:
  - draft bodies at runtime
  - email bodies (copied from drafts on send)
- MinIO:
  - attachment objects at runtime
- In-memory stores:
  - test-only draft body, attachment object, and send queue implementations

Key files:

- [migrations/0001_init.sql](/C:/Users/ASUS/Documents/work/rcmail/backend/migrations/0001_init.sql)
- [migrations/0002_drafts.sql](/C:/Users/ASUS/Documents/work/rcmail/backend/migrations/0002_drafts.sql)
- [migrations/0003_attachments.sql](/C:/Users/ASUS/Documents/work/rcmail/backend/migrations/0003_attachments.sql)
- [migrations/0004_emails.sql](/C:/Users/ASUS/Documents/work/rcmail/backend/migrations/0004_emails.sql)
- [crates/api/src/auth.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/auth.rs)
- [crates/api/src/drafts.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/drafts.rs)
- [crates/api/src/draft_routes.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/draft_routes.rs)
- [crates/api/src/attachments.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/attachments.rs)
- [crates/api/src/attachment_routes.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/attachment_routes.rs)
- [crates/api/src/emails.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/emails.rs)
- [crates/api/src/email_routes.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/email_routes.rs)
- [crates/api/src/mailbox_routes.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/mailbox_routes.rs)
- [crates/api/src/label_routes.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/label_routes.rs)
- [crates/api/src/send_routes.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/send_routes.rs)
- [crates/api/src/queue.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/queue.rs)

## Quick Setup

### Prerequisites

- Rust toolchain
- Docker Desktop with Compose support
- a POSIX shell such as `sh` or Git Bash for the helper script

### Environment

From the repository root:

```sh
cp .env.example .env
```

Important defaults:

- `MAIL_DOMAIN=rcmail.local`
- `POSTGRES_PORT=5432`
- `MONGO_PORT=27017`
- `API_BIND=0.0.0.0:8080`

### Start Postgres for Tests

From the repository root:

```sh
docker compose up -d postgres
```

### Run the Backend Test Suite

From `backend/`:

```sh
export DATABASE_URL='postgres://rcmail:rcmail@localhost:5432/rcmail'
cargo test --workspace
```

## Verification Guide

The repo-level verifier is [../scripts/smoke.sh](/C:/Users/ASUS/Documents/work/rcmail/scripts/smoke.sh).

It currently checks:

- `docker compose config`
- local Postgres startup when requested
- `cargo test --workspace`

Run it from the repository root:

```sh
./scripts/smoke.sh
```

If Postgres is already running:

```sh
./scripts/smoke.sh --skip-postgres-up
```

## Notes on Verification

- The verified path covers auth, mailbox provisioning, draft CRUD, attachment pipeline, send acceptance with sent-mailbox copy, outbound delivery, inbound ingestion with spam classification, mailbox retrieval, threads, state transitions, and custom labels.
- The Compose graph is broader than the implemented backend behavior by design.
- `sqlx::test` creates temporary databases, so do not run multiple workspace test jobs against the same Postgres instance at the same time.
