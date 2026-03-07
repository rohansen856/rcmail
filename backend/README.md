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
- `worker`
  - runtime scaffold with heartbeat loop
- SQL migrations
  - `users`
  - `mailboxes`
  - `refresh_sessions`
  - `drafts`

Deferred:

- attachments
- send acceptance and `sent` persistence
- outbound delivery worker
- inbound SMTP ingestion
- search indexing
- realtime notifications

## Crates

```text
crates/core    Shared config, telemetry, auth primitives
crates/api     HTTP API, Postgres repositories, draft routes
crates/worker  Background worker scaffold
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

The worker binary in [crates/worker/src/main.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/worker/src/main.rs) is still a scaffold. It starts and logs a periodic heartbeat.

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

## Storage Split

- Postgres:
  - users
  - mailboxes
  - refresh sessions
  - draft metadata
- MongoDB:
  - draft bodies at runtime
- In-memory store:
  - test-only draft body implementation for route tests

Key files:

- [migrations/0001_init.sql](/C:/Users/ASUS/Documents/work/rcmail/backend/migrations/0001_init.sql)
- [migrations/0002_drafts.sql](/C:/Users/ASUS/Documents/work/rcmail/backend/migrations/0002_drafts.sql)
- [crates/api/src/auth.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/auth.rs)
- [crates/api/src/drafts.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/drafts.rs)
- [crates/api/src/draft_routes.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/draft_routes.rs)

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

- The verified path today is the backend foundation, auth, mailbox provisioning, and draft CRUD behavior.
- The Compose graph is broader than the implemented backend behavior by design.
- `sqlx::test` creates temporary databases, so do not run multiple workspace test jobs against the same Postgres instance at the same time.
