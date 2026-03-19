# Implementation Tickets

This backlog turns the roadmap into execution-sized work items. IDs are ordered so the first engineer can start from `RCM-001` and work downward without reopening product decisions.

## Epic A: Foundation and MVP Stack

### RCM-001 Repository Foundation ✅

- Goal: establish the repository layout, backend workspace, environment contract, and baseline docs.
- Scope:
  - keep `backend`, `frontend`, `docker`, `docs`, `infra`, and `scripts` in place
  - add `.env.example`, `.gitignore`, README, ADRs, and the roadmap-derived backlog
  - lock naming conventions for services, jobs, and mailboxes
- Depends on: none
- Acceptance:
  - a new engineer can understand the repo layout and where new work belongs
  - the locked MVP decisions are documented in ADR form

### RCM-002 Docker Compose Baseline ✅

- Goal: stand up the MVP service topology for local development.
- Scope:
  - add `docker-compose.yml` for `api`, `worker`, `postgres`, `mongodb`, `redis`, `minio`, `elasticsearch`, `postfix`, `spamassassin`, and `nginx`
  - add config stubs for Nginx, Postfix, SpamAssassin, MinIO bootstrapping, and Elasticsearch init
  - add a smoke-check script for local validation
- Depends on: `RCM-001`
- Acceptance:
  - `docker compose config` succeeds
  - the service graph reflects the locked MVP stack
  - local configuration is sourced from `.env`

## Epic B: Identity and Mailbox Core

### RCM-003 Auth and Session Model ✅

- Goal: implement the first real API surface for user identity.
- Scope:
  - registration, login, refresh, logout, current-user endpoints
  - Argon2 password hashing
  - Postgres-backed refresh-token/session storage
- Depends on: `RCM-001`, `RCM-002`
- Acceptance:
  - a user can authenticate end to end
  - revoked refresh tokens stop working

### RCM-004 Mailbox Provisioning ✅

- Goal: provision canonical mailbox containers for each new user.
- Scope:
  - create `inbox`, `sent`, `drafts`, `spam`, and `trash`
  - enforce mailbox ownership in API access
  - expose mailbox listing and counts
- Depends on: `RCM-003`
- Acceptance:
  - every user gets the default mailbox set at account creation
  - mailbox queries are ownership safe

## Epic C: Drafts, Compose, and Attachments

### RCM-005 Draft Persistence ✅

- Goal: make drafts a first-class server-backed object.
- Scope:
  - create, update, get, list, and delete draft APIs
  - persist metadata in Postgres and bodies in MongoDB
  - support autosave-safe partial updates
- Depends on: `RCM-004`
- Acceptance:
  - the same draft can be resumed across sessions
  - autosave does not require rebuilding the draft payload each time

### RCM-006 Attachment Pipeline ✅

- Goal: attach files to drafts and sent mail through MinIO.
- Scope:
  - upload API
  - object naming convention by user and mail ID
  - attachment metadata table and authorized download flow
- Depends on: `RCM-005`
- Acceptance:
  - attachments land in MinIO and remain linked to the parent draft or message
  - unauthorized users cannot fetch attachments

## Epic D: Outbound Mail

### RCM-007 Send Acceptance and Sent-Mail Copy ✅

- Goal: accept outbound mail synchronously and record the sender copy immediately.
- Scope:
  - validate recipients and payload
  - transition draft to sendable message
  - write sender copy to `sent` before SMTP completion
  - enqueue outbound work in Redis
- Depends on: `RCM-005`, `RCM-006`
- Acceptance:
  - a just-sent message appears in `sent` immediately
  - queued delivery state is visible in message metadata

### RCM-008 Outbound Worker and Postfix Integration ✅

- Goal: deliver accepted messages asynchronously through Postfix.
- Scope:
  - Redis consumer for `email_send_queue`
  - MIME assembly from canonical records
  - retry and failure classification
  - Postfix submission integration for local delivery
- Depends on: `RCM-007`
- Acceptance:
  - local-to-local delivery works in the Compose environment
  - failure states are visible and retriable

## Epic E: Inbound Mail and Mailbox Reads

### RCM-009 Inbound Ingestion and Spam Flow ✅

- Goal: ingest local-domain inbound mail into canonical storage.
- Scope:
  - Postfix handoff into a worker-owned ingest path
  - SpamAssassin classification
  - MIME parsing, persistence, duplicate checks, and mailbox routing
- Depends on: `RCM-008`
- Acceptance:
  - inbound mail reaches inbox or spam without Dovecot in the path
  - canonical metadata, body, and attachments are persisted

### RCM-010 Mailbox Retrieval and State Changes ✅

- Goal: expose real mailbox behavior over stored messages.
- Scope:
  - inbox, sent, drafts, spam, and trash listing
  - message detail and thread retrieval
  - read, star, label, trash, restore, spam, restore-from-spam, hard delete
- Depends on: `RCM-009`
- Acceptance:
  - mailbox state transitions update canonical records consistently
  - thread retrieval uses stored mail headers

## Epic F: Derived Views and UX Integration

### RCM-011 Search and Notification Workers ✅

- Goal: build asynchronous read models on top of canonical mail storage.
- Scope:
  - Elasticsearch indexing pipeline
  - mailbox-aware search API
  - Redis pub/sub notifications for new mail and mailbox count changes
- Depends on: `RCM-010`
- Acceptance:
  - search is eventually consistent and usable
  - realtime events never become the source of truth

### RCM-012 Web Client Foundation ✅

- Goal: start the Next.js application only after backend contracts are stable.
- Scope:
  - login, inbox, thread, drafts, compose, spam, trash
  - draft autosave integration
  - attachment upload and websocket-driven refresh
- Depends on: `RCM-005`, `RCM-010`, `RCM-011`
- Acceptance:
  - the browser can complete login, draft, send, receive, search, and mailbox actions against the real backend

## Epic G: Hardening ⬜ (next)

### RCM-013 Operations and Abuse Controls

- Goal: make the local MVP observable and safe enough to evolve.
- Scope:
  - health and readiness coverage
  - structured logs and correlation IDs
  - attachment size limits
  - queue visibility, retry metrics, and backup notes
- Depends on: `RCM-002` through `RCM-011`
- Acceptance:
  - failures are diagnosable from logs and service state
  - the MVP can be operated locally without guessing

