# RCMail

Single-domain, web-only email platform MVP.

The repository is being built backend-first. Frontend work is intentionally deferred until the backend message lifecycle is stable.

## Current Status

Implemented and verified today:

- Rust workspace with `api`, `worker`, and shared `rcmail-core`
- configuration loading and structured telemetry bootstrap
- API root, health, and readiness routes
- worker runtime scaffold with heartbeat loop
- Postgres-backed auth and refresh-session model
- default mailbox provisioning: `inbox`, `sent`, `drafts`, `spam`, `trash`
- draft persistence foundations:
  - Postgres draft metadata
  - Mongo-backed draft body store for runtime
  - in-memory draft body store for API tests
- draft CRUD API:
  - create
  - list
  - get
  - update with partial autosave-style patches
  - delete

Not implemented yet:

- attachments
- send acceptance and `sent` persistence
- outbound worker delivery
- inbound ingestion
- search
- realtime notifications
- frontend client

## Repository Layout

```text
backend/   Rust workspace and migrations
frontend/  Deferred web client scaffold
docker/    Dockerfiles and service configuration
docs/      Roadmap, backlog, ADRs
infra/     Infrastructure notes
scripts/   Local verification helpers
```

## Implemented Runtime Shape

### API

The API binary in [backend/crates/api/src/main.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/main.rs) currently:

- loads config from environment
- connects to Postgres
- runs SQL migrations
- connects to MongoDB
- starts the Actix HTTP server

Readiness currently requires:

- Postgres query success
- MongoDB ping success

### Worker

The worker in [backend/crates/worker/src/main.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/worker/src/main.rs) is still a scaffold. It starts, logs configuration, and emits a heartbeat on the configured interval.

## Implemented API Surface

### Infrastructure routes

- `GET /`
- `GET /health`
- `GET /ready`

### Auth routes

- `POST /auth/register`
- `POST /auth/login`
- `POST /auth/refresh`
- `POST /auth/logout`
- `GET /auth/me`

Current auth behavior:

- registration is restricted to the configured single domain
- passwords must be at least 8 characters
- passwords are hashed with Argon2
- access tokens and refresh tokens are JWTs
- refresh sessions are stored in Postgres and revoked on logout
- new users receive the default mailbox set immediately

### Draft routes

- `POST /drafts`
- `GET /drafts`
- `GET /drafts/{draft_id}`
- `PATCH /drafts/{draft_id}`
- `DELETE /drafts/{draft_id}`

Current draft behavior:

- draft metadata is stored in Postgres
- draft body content is stored through the draft body store abstraction
- updates support partial patch semantics suitable for autosave
- draft ownership is enforced through the authenticated user context

The draft repository and body store live in [backend/crates/api/src/drafts.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/drafts.rs). The HTTP routes live in [backend/crates/api/src/draft_routes.rs](/C:/Users/ASUS/Documents/work/rcmail/backend/crates/api/src/draft_routes.rs).

## Data Model Implemented So Far

SQL migrations currently define:

- `users`
- `mailboxes`
- `refresh_sessions`
- `drafts`

Files:

- [backend/migrations/0001_init.sql](/C:/Users/ASUS/Documents/work/rcmail/backend/migrations/0001_init.sql)
- [backend/migrations/0002_drafts.sql](/C:/Users/ASUS/Documents/work/rcmail/backend/migrations/0002_drafts.sql)

Current storage split:

- Postgres: auth, mailboxes, refresh sessions, draft metadata
- MongoDB: draft bodies at runtime
- in-memory draft body store: test-only fallback to keep API tests deterministic when Mongo is not part of the test harness

## Local Setup

### Prerequisites

- Rust toolchain
- Docker Desktop with Compose support
- PowerShell

### Environment

1. Copy `.env.example` to `.env`.
2. Review the locked decisions in [roadmap.md](/C:/Users/ASUS/Documents/work/rcmail/roadmap.md).
3. Review the implementation backlog in [docs/implementation-tickets.md](/C:/Users/ASUS/Documents/work/rcmail/docs/implementation-tickets.md).

Important environment defaults:

- `MAIL_DOMAIN=rcmail.local`
- Postgres local port: `5432`
- Mongo local port: `27017`
- API bind: `0.0.0.0:8080`
- Nginx port in Compose: `8088`

## Verification

The repo includes a verification script at [scripts/smoke.ps1](/C:/Users/ASUS/Documents/work/rcmail/scripts/smoke.ps1).

What it verifies right now:

- `docker compose config` is valid
- local Postgres can be started from Compose
- `cargo test --workspace` passes with the project test database URL

Run it with:

```powershell
./scripts/smoke.ps1
```

Manual equivalent:

```powershell
docker compose config
docker compose up -d postgres
cd backend
$env:DATABASE_URL='postgres://rcmail:rcmail@localhost:5432/rcmail'
cargo test --workspace
```

## Compose Notes

The repository already contains a full MVP Compose baseline in [docker-compose.yml](/C:/Users/ASUS/Documents/work/rcmail/docker-compose.yml) for:

- `api`
- `worker`
- `postgres`
- `mongodb`
- `redis`
- `minio`
- `elasticsearch`
- `postfix`
- `spamassassin`
- `nginx`

That Compose graph is ahead of the implemented feature set by design. Today, the code that is actually exercised and verified end to end is the backend foundation, auth, mailbox provisioning, and draft CRUD flow.

## Documentation

- [PLAN.md](/C:/Users/ASUS/Documents/work/rcmail/PLAN.md)
- [roadmap.md](/C:/Users/ASUS/Documents/work/rcmail/roadmap.md)
- [docs/implementation-tickets.md](/C:/Users/ASUS/Documents/work/rcmail/docs/implementation-tickets.md)
- [docs/adr/README.md](/C:/Users/ASUS/Documents/work/rcmail/docs/adr/README.md)

## Next Backend Milestone

The next backend slice is the attachment pipeline:

1. object-store abstraction
2. attachment metadata schema
3. upload and download APIs
4. MinIO runtime integration
5. route and repository tests before moving to send acceptance
