# Email Server and Client MVP Roadmap

## 1. Purpose

This roadmap translates the high-level system design in `PLAN.md` into an execution sequence for building an MVP Gmail-like platform with:

- Rust backend services
- Docker and Docker Compose for all supporting software and local environments
- PostgreSQL for relational metadata
- MongoDB for email body storage
- MinIO for attachments
- Redis for queues and pub/sub
- Elasticsearch for search
- Postfix for SMTP delivery and receipt
- Dovecot for future IMAP access, explicitly deferred beyond the MVP
- SpamAssassin for spam filtering
- Nginx as reverse proxy
- Next.js frontend, intentionally deferred until the backend and mail infrastructure are stable, but still the only client in MVP

This document is written as an implementation roadmap, not a final system specification. It now reflects the locked MVP product choices: single-domain only, web app only, drafts required, sent mail visible immediately after acceptance, application data as the source of truth, and local delivery only for MVP validation.

## 2. Delivery Principles

### 2.1 Backend and infrastructure before frontend

The frontend is not the critical path for this system. The hard part is not rendering inbox screens; it is building a reliable message lifecycle across SMTP, storage, indexing, local delivery, and internal APIs. The roadmap therefore prioritizes:

1. local infrastructure
2. backend service boundaries
3. data contracts
4. outbound and inbound mail flow
5. operability, reliability, and security
6. frontend implementation after the backend contract stabilizes

### 2.2 Docker Compose is the local default

All stateful and third-party supporting components should run through Docker Compose in development and early integration environments. That includes:

- `postgres`
- `mongodb`
- `redis`
- `minio`
- `elasticsearch`
- `postfix`
- `spamassassin`
- `nginx`

The Rust and Next.js applications may run either directly on the host for fast iteration or as Compose services, but the roadmap assumes Compose definitions exist for them as well so the entire stack can be started consistently. `dovecot` is intentionally excluded from the MVP Compose baseline because IMAP is deferred until a later phase.

### 2.3 Build thin vertical slices

Every major milestone should produce something testable end to end. For example:

- do not build search before email persistence exists
- do not build realtime before inbound delivery works
- do not build a polished compose screen before the outbound API and worker pipeline are reliable

### 2.4 Treat email as an asynchronous system

The roadmap assumes queue-backed workflows for message sending, ingestion, indexing, and notifications. Synchronous HTTP APIs should acknowledge accepted work quickly and hand off long-running operations to workers.

### 2.5 Do not over-fragment services too early

`PLAN.md` lists multiple Rust services. That is directionally correct, but for MVP the safest sequence is:

- define domain boundaries early
- keep deployable units minimal until the flows are proven
- split binaries or services only when contracts are stable and operational value is clear

This avoids spending time on distributed-service complexity before the mail platform itself works.

## 3. Scope Anchored to PLAN.md

### 3.1 MVP functional capabilities

The roadmap is designed to deliver these user-visible capabilities from `PLAN.md`:

- register and log in
- create, autosave, and send drafts
- send email
- receive email
- list inbox mail
- read threaded conversations
- search messages
- add labels
- mark read or unread
- star messages
- upload and retrieve attachments
- handle spam mail
- delete mail

### 3.2 MVP non-functional targets

The implementation sequence should work toward these targets from `PLAN.md`:

- inbox load under 200 ms in normal development-scale scenarios
- search responses under 1 second
- horizontally scalable service layer where practical
- async email processing
- eventual consistency for search indexing and some secondary views

### 3.3 Explicitly deferred until backend maturity

These are later-priority items in this roadmap even if they appear in the final product vision:

- polished rich-text compose UX
- advanced client-side state management
- visual mailbox refinement
- aggressive UI optimization
- non-essential frontend animation and design work
- IMAP interoperability
- multi-domain mailbox support
- public internet deliverability and DNS reputation work

## 4. Architecture Decisions Locked for MVP

These decisions are now locked for the MVP and should be treated as implementation constraints rather than open design questions.

### 4.1 Rust service topology

Chosen MVP direction:

- one Rust workspace with shared domain modules
- one `api` binary for HTTP APIs, auth, drafts, mailbox access, attachments, and websocket delivery
- one `worker` binary for outbound sending, inbound ingestion, spam processing orchestration, indexing, and other background jobs
- internal boundaries kept clean enough to split later if operational pressure justifies it

Reason:

- faster delivery
- simpler local debugging
- fewer moving network contracts in the first milestones

### 4.2 Source of truth for mailbox state

Chosen MVP direction:

- application datastores are canonical: Postgres for metadata, MongoDB for bodies, and MinIO for attachments
- Redis is transport only for jobs and pub/sub
- Elasticsearch is a derived read model only
- Dovecot is not part of the MVP critical path and, if introduced later, must act as a compatibility layer synchronized from application state rather than as the primary store

This is one of the most important design choices in the program because it influences:

- message identifiers
- read and unread status synchronization
- future IMAP compatibility
- deletion semantics
- migration complexity later

### 4.3 Internal email identity model

Chosen MVP direction:

- the system is single-domain first
- each platform user maps to one mailbox identity in that domain
- aliases are deferred
- multi-domain routing is deferred

### 4.4 Message storage and canonical identifiers

Chosen MVP direction:

- the application generates and owns the canonical internal message UUID
- RFC `Message-ID` is stored separately and never replaces the internal primary identifier
- threads are computed from `Message-ID`, `In-Reply-To`, and `References`
- inbound duplicate handling is based on canonical header checks plus mailbox context
- subject-only fuzzy threading is out of scope for MVP

### 4.5 Authentication model

Chosen MVP direction:

- JWT access tokens plus refresh tokens
- refresh tokens stored in Postgres and revoked on logout
- Argon2 password hashing
- password reset and email verification are deferred unless later product scope pulls them in

### 4.6 Delivery environment assumptions

Chosen MVP direction:

- purely local development and controlled local delivery first
- public internet delivery is deferred beyond MVP
- DNS, DKIM, SPF, DMARC, and internet reputation work are not required for MVP validation

This matters because SMTP delivery on the public internet depends heavily on DNS, TLS, IP reputation, PTR records, DKIM, SPF, and DMARC, which are operational concerns beyond application code.

## 5. Recommended Milestone Sequence

The milestones below are intentionally ordered to reduce rework and bring the riskiest parts of the system forward.

## 6. Milestone 0: Decision Lock and Repository Foundation

### Objective

Create a stable delivery foundation before coding the mail flows.

### Why this milestone comes first

The current `PLAN.md` is a blueprint, not an execution contract. If implementation starts before core decisions are locked, the team will almost certainly rework storage models, worker contracts, and mail integration paths.

### Detailed work

#### 6.0.1 Repository structure

Define a repository layout that supports both backend-first delivery and future frontend work. A practical MVP structure would include:

- `backend/`
- `frontend/`
- `infra/`
- `docker/`
- `docs/`
- `scripts/`

Inside `backend/`, create a structure that can support either one binary or multiple binaries without invalidating the domain model. Domain modules should be separated even if they are compiled into one executable.

#### 6.0.2 ADRs for critical choices

Write short architecture decision records for:

- service topology
- canonical message storage model
- message ID strategy
- queue and worker contract model
- future IMAP compatibility boundary
- attachment metadata model

These do not need to be long, but they must exist so future implementation can refer to a stable decision record.

#### 6.0.3 Environment contract

Define the minimum local environment contract:

- required Docker version
- required Docker Compose support
- Rust toolchain version
- Node.js version for future frontend work
- environment variable conventions
- secrets handling approach for development

#### 6.0.4 Coding and testing standards

Agree on:

- Rust formatting and linting
- migration tooling
- test categories: unit, integration, contract, end-to-end
- container naming conventions
- logging format

#### 6.0.5 Core API and event vocabulary

Before implementation, define the names and intent of the main events and jobs:

- email accepted for send
- send worker started
- send worker completed
- inbound email received
- inbound email classified as spam
- email persisted
- email indexed
- user notification emitted

If the event language is inconsistent early, the worker system becomes difficult to maintain.

### Deliverables

- repository skeleton
- ADR documents
- environment bootstrap documentation
- base `.env.example`
- initial service naming scheme

### Exit criteria

- the team can explain where each major component will live
- the team has chosen a canonical source of truth for message state
- local setup prerequisites are documented
- the next milestone can begin without unresolved foundation questions

### Risks to manage

- over-design before implementation
- choosing an ingestion or storage model that undermines future compatibility work
- defining too many deployable services too early

## 7. Milestone 1: Docker Compose Infrastructure Baseline

### Objective

Stand up the full local backbone of the system and prove the containers can communicate correctly.

### Why this milestone matters

This project depends on many stateful services. If the team delays infrastructure integration, backend implementation will proceed against mocks and then fail during real integration. The earlier Compose is working, the earlier real constraints surface.

### Detailed work

#### 7.1.1 Compose topology

Create a Docker Compose stack that includes at minimum:

- `nginx`
- `api`
- `worker`
- `postgres`
- `mongodb`
- `redis`
- `minio`
- `elasticsearch`
- `postfix`
- `spamassassin`

The Compose file should define:

- stable service names
- explicit networks
- mounted volumes for persistent data
- health checks
- environment variables
- startup dependencies where helpful

Do not rely only on `depends_on`; include health and readiness checks so application code waits for services that are actually available.

#### 7.1.2 Persistent volumes

Create durable local volumes for:

- Postgres data
- MongoDB data
- Redis data if persistence is desired for development scenarios
- MinIO object data
- Elasticsearch data
- Postfix mail queue and relevant config
- inbound mail spool or handoff storage used by the worker pipeline

This prevents losing state every time the stack restarts and makes debugging mail flows easier.

#### 7.1.3 Network design

Define at least:

- an internal application network for service-to-service communication
- an edge-facing layer where Nginx terminates incoming HTTP traffic

Mail-related ports should be exposed deliberately rather than broadly. The team should know exactly which ports are for:

- HTTP or HTTPS
- SMTP
- submission
- management interfaces such as MinIO console if enabled in development

#### 7.1.4 Configuration scaffolding

Provide version-controlled sample configs for:

- Nginx routing
- Postfix
- SpamAssassin
- MinIO bucket bootstrapping if needed
- Elasticsearch index setup script

The exact production-grade configs can evolve later, but the local equivalents must exist early.

#### 7.1.5 Smoke verification

Add scripts or commands that verify:

- Postgres accepts connections
- MongoDB accepts connections
- Redis queue commands work
- MinIO bucket access works
- Elasticsearch responds and can create an index
- Postfix starts and accepts test SMTP input
- SpamAssassin responds to a basic scan
- Nginx routes a request to the API
- the `worker` service can start and reach required dependencies

### Deliverables

- `docker-compose.yml` or split Compose files
- initial service configuration files
- persistent volume mapping
- environment variable template
- smoke test script set

### Exit criteria

- the whole stack starts on a clean machine with documented steps
- each dependency passes a basic health check
- service-to-service name resolution works inside Compose
- the backend can connect to every required datastore and infrastructure component

### Risks to manage

- Elasticsearch resource consumption on development machines
- Postfix and SpamAssassin configuration complexity
- inconsistent container startup ordering causing flaky development runs

## 8. Milestone 2: Core Backend Skeleton, Auth, and Metadata Persistence

### Objective

Create the first reliable application surface: identity, mailbox ownership, and relational metadata persistence.

### Why this comes before mail delivery

Without users, mailboxes, tokens, and database migrations, the platform has no stable ownership model for any message. Outbound and inbound mail flows both depend on a consistent user and mailbox foundation.

### Detailed work

#### 8.2.1 Backend application skeleton

Set up the Rust backend with:

- a workspace containing `api` and `worker` binaries
- configuration loading
- structured logging
- HTTP server bootstrap
- health endpoint
- readiness endpoint
- graceful shutdown

This should already connect to Postgres and Redis at minimum.

#### 8.2.2 Migration system

Add a migration workflow for Postgres. Initial schema should cover:

- `users`
- `mailboxes`
- `emails`
- `email_recipients`
- `labels`
- `email_labels`

The roadmap also recommends adding supporting tables or columns early where needed for operational clarity, for example:

- delivery status
- spam classification status
- read status
- starred status
- deletion markers
- draft status and draft update timestamps
- refresh session records
- timestamps for indexing lifecycle

If these are deferred, later migrations may become more disruptive.

#### 8.2.3 User lifecycle

Implement:

- register endpoint
- login endpoint
- refresh token flow
- password hashing with Argon2
- basic session validation

At this stage the goal is correctness and secure persistence, not polished account UX.

#### 8.2.4 Mailbox provisioning

When a user is created, provision default logical mailboxes such as:

- inbox
- sent
- drafts
- spam
- trash

#### 8.2.5 Authorization model

Define how the backend ensures:

- a user only sees their own messages
- mailbox-scoped operations are ownership-checked
- internal worker actions can act with service authority without bypassing auditability

#### 8.2.6 Initial API contracts

Publish the first backend contracts for:

- authentication
- current user lookup
- mailbox listing
- draft creation and retrieval stubs
- health and readiness

### Deliverables

- Rust backend scaffold
- Postgres migration baseline
- auth endpoints
- token issuance and validation
- mailbox provisioning flow
- initial API documentation

### Exit criteria

- a user can register and log in
- a user receives default mailbox records
- authenticated requests resolve the current user correctly
- database migrations run reliably from a clean environment

### Risks to manage

- weak token revocation strategy
- over-coupling auth logic to future frontend assumptions
- schema gaps that make mail lifecycle modeling awkward later

## 9. Milestone 3: Email Domain Model, Attachment Pipeline, and Draft/Compose API

### Objective

Create the application-level primitives required for draft handling and email creation before attempting external delivery.

### Why this is separate from SMTP

The platform should be able to accept, validate, and persist messages internally before it tries to send them over SMTP. This separates business correctness from network delivery concerns.

### Detailed work

#### 9.3.1 Email creation model

Define the internal model for an email at creation time, including:

- sender
- recipients by type: `to`, `cc`, `bcc`
- subject
- plain text body
- HTML body
- headers
- attachments
- message state

Explicitly define which fields are user-controlled and which are system-generated.

#### 9.3.2 MongoDB body persistence

Implement body storage in MongoDB for:

- `text_body`
- `html_body`
- headers
- optional parsed content metadata

Ensure the document stores the internal email ID so relational metadata and document content can be joined deterministically.

#### 9.3.3 MinIO attachment handling

Create:

- upload endpoint or upload flow
- object naming convention
- attachment metadata persistence in Postgres
- validation for file size and content type
- retrieval mechanism for authorized users

The object storage path convention proposed in `PLAN.md` should be preserved unless a stronger reason emerges to change it.

#### 9.3.4 Draft and send-request API

Drafts are a required MVP capability. Implement server-backed draft APIs that:

- create drafts
- update drafts incrementally so the web client can autosave
- retrieve and list drafts
- delete drafts
- validate recipients and message fields before send
- persist metadata, bodies, and attachment references while the message is still a draft
- transition a draft into an accepted-for-send message without rebuilding the message from scratch

#### 9.3.5 RFC header and identifier generation

Generate and store:

- internal UUID
- RFC `Message-ID`
- timestamps
- thread ancestry headers when applicable

This must be defined before sending begins, otherwise thread reconstruction will be inconsistent later.

### Deliverables

- email creation domain model
- draft create, update, list, get, and delete APIs
- MongoDB persistence integration
- MinIO attachment integration
- email acceptance API
- attachment metadata schema

### Exit criteria

- an authenticated user can create, autosave, retrieve, and delete drafts with recipients, bodies, and attachments
- metadata lands in Postgres
- body content lands in MongoDB
- attachments land in MinIO
- the backend records enough metadata to hand the message to a send worker

### Risks to manage

- attachment naming collisions
- inconsistent transactional behavior across Postgres, MongoDB, and MinIO
- failure handling when one persistence step succeeds and another fails

## 10. Milestone 4: Outbound Email Delivery Pipeline

### Objective

Deliver mail from the application to local or controlled-environment recipients through an asynchronous SMTP pipeline.

### Why this milestone is critical

This is the first true end-to-end proof that the product is more than a CRUD application. It validates queueing, worker execution, MIME assembly, SMTP integration, and delivery state tracking.

### Detailed work

#### 10.4.1 Redis queue contract

Define the send queue payload clearly. It should include enough information for the worker to reconstruct the message without embedding the full body redundantly if the body can be loaded by ID.

The queue design should specify:

- job ID
- email ID
- retry count
- enqueue timestamp
- failure classification if requeued

#### 10.4.2 Send worker

Implement a worker that:

- consumes `email_send_queue`
- loads metadata and body content
- resolves attachment references
- constructs a proper MIME message
- submits the message to Postfix
- updates delivery state

The worker must distinguish between:

- transient failure
- permanent failure
- local validation failure
- downstream SMTP rejection

#### 10.4.3 Postfix integration

Configure Postfix to accept mail from the application and relay to local or controlled test recipients. Validate:

- submission path
- TLS behavior where relevant
- relay restrictions
- logging visibility

#### 10.4.4 Delivery status model

Add state transitions such as:

- accepted
- queued
- sending
- sent
- deferred
- failed

This model is needed for observability and for any future sent-mail UI.

#### 10.4.5 Sent mailbox behavior

For MVP, the sender copy must be written to the sent mailbox immediately after acceptance, before SMTP submission succeeds or fails. Delivery state should continue to update asynchronously after that point.

#### 10.4.6 End-to-end send verification

Prove local-to-local delivery within the Compose environment, with optional controlled-environment test inboxes only as a later extension.

### Deliverables

- Redis send queue
- send worker
- MIME assembly logic
- Postfix submission integration
- delivery status tracking

### Exit criteria

- a persisted email can be queued and processed asynchronously
- the worker can submit mail to Postfix
- delivery status is visible in application metadata
- failed sends are retried or marked definitively according to policy

### Risks to manage

- malformed MIME generation
- unclear failure semantics between Postfix and the application
- overcomplicating the MVP around public internet deliverability before it is in scope

## 11. Milestone 5: Inbound Mail Reception, Spam Classification, and Persistence

### Objective

Receive single-domain local mail through SMTP, pass it through spam filtering, persist it, and make it available to users.

### Why this milestone is one of the highest-risk areas

Inbound mail combines the most moving parts:

- SMTP receipt
- parsing raw email
- spam classification
- mailbox routing
- body extraction
- metadata persistence
- attachment extraction
- indexing handoff
- user notification handoff

This is a much harder problem than basic outbound delivery, so it deserves a dedicated milestone.

### Detailed work

#### 11.5.1 Inbound receipt contract

For MVP, Postfix should hand raw mail off to an application-managed spool or equivalent ingestion handoff owned by the worker. Do not deliver into Dovecot or any IMAP-first mailbox format in the MVP path.

#### 11.5.2 SpamAssassin integration

Wire the inbound pipeline so received mail is classified before final persistence or mailbox placement. Define:

- spam score threshold
- handling of probable spam
- whether spam mail is still fully stored and indexed
- whether users can recover false positives

#### 11.5.3 MIME and header parsing

Build or integrate robust parsing for:

- sender envelope
- visible sender headers
- recipient headers
- subject encoding
- plain text and HTML alternatives
- attachments
- `Message-ID`
- `In-Reply-To`
- `References`
- timestamps

This parser is foundational for threading, search, display, and attachment handling.

#### 11.5.4 User and mailbox routing

Determine how inbound addresses map to platform users and mailboxes. At minimum, the system needs:

- single-domain recipient lookup
- unknown recipient rejection or bounce handling
- routing to inbox or spam mailbox
- duplicate detection strategy

#### 11.5.5 Persistence pipeline

Persist inbound mail into:

- Postgres for metadata
- MongoDB for bodies and headers
- MinIO for attachments if extracted to object storage

This should produce the same logical email representation used by outbound and retrieval flows where possible.

#### 11.5.6 Event emission for downstream systems

Once persistence succeeds, enqueue:

- indexing job
- notification job

Do not make search indexing or notification delivery block the inbound receipt path.

### Deliverables

- inbound SMTP handoff design centered on the worker-owned ingest path
- ingestion worker
- spam classification flow
- MIME parsing and persistence
- downstream queue emission

### Exit criteria

- a received email can enter through Postfix and reach application persistence
- spam and non-spam messages are routed distinctly
- threading headers are captured
- attachment extraction works for inbound messages

### Risks to manage

- choosing an inbound handoff model that undermines the application-owned source of truth
- partial persistence during complex MIME parsing failures
- false-positive spam routing without recovery tools

## 12. Milestone 6: Retrieval APIs, Mailbox Semantics, and Threading

### Objective

Expose stable APIs for reading mail and implement mailbox behavior that feels like a real email system.

### Why this milestone follows inbound and outbound flows

Retrieval should be built on top of actual persisted message flows, not on placeholder data models. Once mail can be sent and received, retrieval semantics can be tested against realistic message states.

### Detailed work

#### 12.6.1 Inbox and mailbox listing APIs

Implement APIs for:

- inbox list
- sent list
- drafts list
- spam list
- trash list
- mailbox counts

The APIs should support:

- pagination
- sorting by time
- unread indicators
- attachment indicator
- mailbox filtering

#### 12.6.2 Email detail and thread APIs

Implement retrieval of:

- a single email
- a conversation thread
- attachments associated with the email
- normalized sender and recipient details

Thread construction should use:

- `Message-ID`
- `In-Reply-To`
- `References`
- fallback heuristics only if explicitly accepted

#### 12.6.3 Mailbox state transitions

Implement application behavior for:

- read and unread
- starred and unstarred
- move to trash
- restore from trash
- permanent delete policy for MVP
- move to spam and restore from spam

Every state change must specify:

- whether it is a hard delete or logical delete
- which tables or documents change
- whether search reindexing is required
- whether draft state, mailbox counts, and notifications must be updated

#### 12.6.4 Label system

Implement:

- label creation
- label assignment
- label removal
- label color metadata

Define clearly whether system folders and user labels are modeled separately or through a shared abstraction.

#### 12.6.5 Performance baseline

Measure inbox retrieval using realistic seeded data so the team can see how close it is to the target of under 200 ms. This is the first milestone where performance should be measured on actual mailbox queries.

### Deliverables

- mailbox listing APIs
- email detail and thread APIs
- state transition endpoints
- label management APIs
- performance baseline scripts

### Exit criteria

- a user can retrieve inbox and thread data from real sent and received messages
- a user can retrieve draft lists and draft detail from real stored draft records
- state transitions behave consistently across mailbox views
- thread grouping works for replies using stored headers
- mailbox listing is performant enough to guide optimization work

### Risks to manage

- thread reconstruction bugs from inconsistent header handling
- expensive joins across Postgres and MongoDB on hot read paths

## 13. Deferred Phase: IMAP Access Through Dovecot (Post-MVP)

### Objective

Document the path for future IMAP interoperability without allowing it to block the current MVP.

### Why this is deferred

The MVP is web-only. IMAP support can be considered only after the application-owned mailbox model, search, realtime behavior, and state transitions are stable in production-like use.

### Detailed work

#### 13.7.1 Dovecot integration model

If this phase is taken on later, Dovecot should see message storage through a compatibility layer rather than by becoming the canonical message store:

- direct filesystem mailbox storage
- database-backed metadata plus message storage adapter
- hybrid synchronization model

This future phase must preserve the application-owned source of truth established in the MVP.

#### 13.7.2 Authentication for IMAP

Implement or configure, if this phase is later approved:

- credential validation
- mailbox namespace mapping
- secure connection behavior

Ensure the auth mechanism is compatible with the application's user store without duplicating identity state unnecessarily.

#### 13.7.3 Mailbox synchronization semantics

Guarantee that at least the following are consistent between the application and IMAP clients:

- new message visibility
- read and unread status
- deletion behavior
- sent folder visibility if applicable

#### 13.7.4 Basic interoperability testing

Test with at least one real IMAP client to verify:

- login
- folder listing
- message fetch
- state update behavior

### Deliverables

- Dovecot integration implementation
- IMAP auth setup
- mailbox synchronization rules
- interoperability test notes

### Exit criteria

- an external IMAP client can authenticate and read mail
- core mailbox states are reflected correctly
- the chosen source-of-truth model remains intact

### Risks to manage

- underestimating the effort to keep application state and IMAP state aligned
- Dovecot integration becoming the de facto storage architecture without explicit control

## 14. Milestone 8: Search and Indexing

### Objective

Provide fast full-text and field-based search using Elasticsearch with eventual consistency.

### Why this comes after reliable persistence

Search is a derived view. It must never become the primary system of record. Once emails are stored reliably and mailbox semantics are stable, indexing can be layered on top cleanly.

### Detailed work

#### 14.8.1 Index schema design

Create an Elasticsearch mapping for fields from `PLAN.md`:

- subject
- sender
- recipient
- body
- labels
- timestamp

Also consider indexing:

- mailbox
- spam status
- attachment presence
- normalized address fields
- thread ID

#### 14.8.2 Indexing worker

Implement a worker consuming `email_index_queue` that:

- loads canonical data
- transforms it into a search document
- writes to Elasticsearch
- records indexing status and failures

#### 14.8.3 Reindex strategy

Define how the system reindexes when:

- labels change
- read or unread state changes if indexed
- spam status changes
- a message is deleted or restored
- mapping changes require rebuilds

#### 14.8.4 Search API

Implement search endpoints supporting:

- free-text terms
- field-aware search such as `from:` and `subject:`
- attachment filters
- pagination
- mailbox filtering

#### 14.8.5 Search performance measurement

Seed a realistic message corpus and validate the target of under 1 second for common queries.

### Deliverables

- Elasticsearch mapping
- indexing worker
- reindex policy
- search API
- seed and benchmark scripts

### Exit criteria

- new or updated messages are indexed asynchronously
- search results reflect the canonical datastore with acceptable eventual consistency
- core search queries return within the target range in development-scale tests

### Risks to manage

- indexing documents that are too denormalized to maintain cleanly
- search drift from source-of-truth records after state transitions
- Elasticsearch resource pressure on local machines

## 15. Milestone 9: Realtime Notifications and User Eventing

### Objective

Notify connected clients when mailbox state changes, especially on new incoming mail.

### Why this is later priority

Realtime delivery is valuable, but only after the underlying message lifecycle is reliable. Otherwise the team will spend time debugging websocket symptoms that actually come from broken mail ingestion.

### Detailed work

#### 15.9.1 Notification event model

Define the payloads for:

- new mail
- mail status changed
- indexing completed if the UI needs it
- mailbox counts changed

#### 15.9.2 Redis pub/sub integration

Use Redis channels such as those proposed in `PLAN.md`:

- `user_notifications`
- `new_mail`
- `mail_status`

Add application logic to publish only after canonical persistence succeeds.

#### 15.9.3 Client delivery gateway

Implement websocket or equivalent push infrastructure in the backend so future frontend clients can subscribe to mailbox changes securely.

#### 15.9.4 Reliability behavior

Define what happens when a user is offline:

- notifications are ephemeral only
- mailbox counts and unread state are rehydrated on next fetch

Do not try to make pub/sub itself the source of truth.

### Deliverables

- notification event definitions
- Redis publish flow
- websocket or push gateway
- auth model for subscriptions

### Exit criteria

- inbound mail can trigger a realtime event for the correct user
- a connected client can receive mailbox updates without polling
- missed realtime events do not corrupt application state

### Risks to manage

- leaking one user's events to another user
- using pub/sub as persistence rather than as notification

## 16. Milestone 10: Security Hardening, Deliverability, and Operations

### Objective

Raise the system from functional MVP to a controlled, operable service that can survive more realistic environments.

### Why this must happen before serious external usage

Email systems are security-sensitive and reputation-sensitive. A platform that can send and receive locally is not automatically safe or internet-ready.

### Detailed work

#### 16.10.1 TLS and reverse proxy hardening

Finalize Nginx behavior for:

- TLS termination
- upstream routing
- request size limits
- upload handling
- security headers where relevant

#### 16.10.2 Mail security standards

Implement and validate:

- SPF
- DKIM
- DMARC

Also document the DNS records, key rotation process, and environment-specific differences between development and real deployment.

#### 16.10.3 Secret management

Remove ad hoc secrets from Compose and establish:

- local secret handling policy
- production secret injection strategy
- key storage rules for JWT and DKIM materials

#### 16.10.4 Observability

Add:

- structured logs for each service
- request correlation IDs
- job correlation IDs
- metrics for queue depth, delivery rate, indexing lag, and mailbox query latency
- dashboards or at least documented metric collection

#### 16.10.5 Backup and recovery

Define and test backup approaches for:

- Postgres
- MongoDB
- MinIO
- Elasticsearch if needed or if reindexing from source is insufficient

Also define restore procedures and data-loss expectations.

#### 16.10.6 Abuse and rate limiting

Add protection for:

- brute-force login attempts
- send abuse
- oversized attachment uploads
- spam relay misuse

### Deliverables

- hardened Nginx and mail configs
- DKIM, SPF, and DMARC setup documentation
- observability instrumentation
- backup and restore playbook
- rate limiting and abuse controls

### Exit criteria

- the team can explain how the system is monitored, recovered, and protected
- public mail deliverability prerequisites are documented and partially validated
- critical secrets are no longer handled casually

### Risks to manage

- assuming application correctness alone guarantees deliverability
- weak operational visibility during queue or ingestion failures

## 17. Milestone 11: Frontend Implementation After Backend Contract Stability

### Objective

Build the Next.js client after backend APIs, message lifecycle, and notification contracts are stable enough to avoid major rework.

### Why frontend is intentionally deferred

The frontend depends on stable answers to:

- how mailboxes are modeled
- how threads are returned
- how search behaves
- when send status becomes visible
- what realtime events look like
- how attachments are uploaded and fetched

If the UI is built before these answers stabilize, it will be rewritten repeatedly.

### Detailed work

#### 17.11.1 Frontend shell

Create the App Router structure already suggested in `PLAN.md`:

- inbox
- mail detail
- compose
- drafts
- sent
- spam
- trash

#### 17.11.2 Data integration layer

Add:

- API client layer
- authentication session handling
- TanStack Query integration
- draft autosave integration
- websocket event integration

#### 17.11.3 Core screens

Implement:

- login and registration
- inbox list
- thread view
- compose and draft flow
- drafts view
- spam and trash views
- label interactions

#### 17.11.4 Attachment UX

Support:

- upload progress
- download links
- attachment indicators in lists and threads

#### 17.11.5 Progressive enhancement

Only after correctness is proven should the team invest in:

- richer compose editor behavior
- refined styling
- keyboard shortcuts
- optimistic updates

### Deliverables

- Next.js app scaffold
- auth flow integration
- mailbox and thread screens
- compose and attachment flows
- websocket-connected UI updates

### Exit criteria

- a user can complete the full lifecycle from login to send, receive, read, search, and manage messages from the web UI
- the UI consumes stable backend contracts without requiring backend redesign

### Risks to manage

- spending time on visual polish before backend correctness
- coupling client behavior too tightly to unstable internal models

## 18. Cross-Cutting Workstreams That Should Run Throughout

These are not single milestones. They should be revisited continuously.

### 18.1 Testing strategy

At every milestone, expand test coverage across:

- unit tests for parsing, validation, and domain logic
- integration tests for Postgres, MongoDB, Redis, MinIO, and Elasticsearch interactions
- end-to-end tests for send and receive flows
- interoperability tests for SMTP behavior, with IMAP tests deferred to the post-MVP compatibility phase

The mail system is integration-heavy. Unit tests alone will not provide enough confidence.

### 18.2 Seed data and fixtures

Maintain realistic fixtures for:

- small mailboxes
- multi-recipient messages
- threaded replies
- spam samples
- attachment-heavy messages
- malformed headers and MIME edge cases

### 18.3 Schema evolution discipline

The team should treat schema and contract changes carefully because this system spans:

- relational storage
- document storage
- object storage
- queues
- search indexes
- mail protocols

### 18.4 Documentation

Continuously document:

- service responsibilities
- queue payload schemas
- message lifecycle diagrams
- recovery steps
- local development workflows

## 19. Suggested Exit Definition for the MVP

The MVP should be considered complete only when all of the following are true:

- users can register and authenticate
- users can create, autosave, retrieve, and delete drafts
- users can send mail through the application and the message is handed off asynchronously
- inbound mail reaches the correct mailbox and is classified for spam
- inbox, sent, drafts, spam, and trash views are backed by real message data
- thread retrieval works using stored mail headers
- labels, read or unread, star, and delete semantics work consistently
- attachments are stored and retrieved correctly
- search is available through Elasticsearch with eventual consistency
- realtime notification works for new mail
- the stack can be started locally with Docker Compose
- operational basics exist for logs, metrics, backup, and mail security setup appropriate to a local-delivery MVP

## 20. Immediate Next Actions

If execution starts right after this roadmap, the first concrete implementation sequence should be:

1. create the Rust workspace with `api` and `worker` binaries
2. create the repository and infrastructure skeleton
3. stand up Docker Compose with health checks for the MVP stack
4. implement auth plus mailbox provisioning, including a drafts mailbox
5. implement server-backed draft persistence and autosave-ready APIs
6. implement send acceptance with immediate sent-mail persistence
7. implement local inbound delivery through Postfix, SpamAssassin, and the worker-owned ingest path

## 21. Locked MVP Decisions

The following product and architecture decisions are now resolved and should not be reopened during MVP implementation unless scope changes materially:

1. The system is single-domain first. Multi-domain support is deferred.
2. The MVP supports only the web application. IMAP interoperability is deferred.
3. Sent mail appears immediately after acceptance, before final SMTP outcome.
4. Application storage is the source of truth. Dovecot, if added later, is only a compatibility layer.
5. Drafts are required in MVP and should be supported through server-backed persistence.
6. Local delivery is acceptable for MVP validation. Public internet delivery is deferred.
