# RCMail

Single-domain, web-only email platform MVP.

This repository is being built backend-first. The frontend is intentionally deferred until the backend mail lifecycle is stable.

## Status

Implemented:

- backend workspace and service scaffolding
- auth and mailbox provisioning
- draft persistence and draft CRUD APIs
- Compose baseline for the planned MVP stack

Not implemented yet:

- attachments
- send acceptance and delivery
- inbound ingestion
- search
- realtime notifications
- frontend client

## Repository Layout

```text
backend/   Rust workspace, migrations, backend docs
frontend/  Deferred web client scaffold
docker/    Dockerfiles and service configuration
docs/      Roadmap, backlog, ADRs
infra/     Infrastructure notes
scripts/   Cross-platform verification helpers
```

## Start Here

- Backend setup and verification: [backend/README.md](/C:/Users/ASUS/Documents/work/rcmail/backend/README.md)
- Product plan: [PLAN.md](/C:/Users/ASUS/Documents/work/rcmail/PLAN.md)
- Execution roadmap: [roadmap.md](/C:/Users/ASUS/Documents/work/rcmail/roadmap.md)
- Implementation backlog: [docs/implementation-tickets.md](/C:/Users/ASUS/Documents/work/rcmail/docs/implementation-tickets.md)
- ADR index: [docs/adr/README.md](/C:/Users/ASUS/Documents/work/rcmail/docs/adr/README.md)

## Current Focus

The next backend milestone is the attachment pipeline:

1. object-store abstraction
2. attachment metadata schema
3. upload and download APIs
4. MinIO runtime integration
5. route and repository tests before moving to send acceptance
