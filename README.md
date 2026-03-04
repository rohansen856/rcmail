# RCMail

Single-domain, web-only email system MVP scaffold.

## Current Scope

- Rust backend workspace with `api`, `worker`, and shared `core`
- Docker Compose baseline for the MVP infrastructure
- Postgres, MongoDB, Redis, MinIO, Elasticsearch, Postfix, SpamAssassin, and Nginx
- Docs for roadmap, implementation tickets, and ADRs
- Frontend directory scaffold only; Next.js implementation is intentionally deferred

## Repository Layout

```text
backend/   Rust workspace and binaries
frontend/  Deferred web client scaffold
docker/    Service configs and Dockerfiles
docs/      Roadmap, tickets, ADRs
infra/     Environment and infrastructure notes
scripts/   Local helper scripts
```

## Quick Start

1. Copy `.env.example` to `.env`.
2. Review the locked decisions in [ROADMAP.md](/C:/Users/ASUS/Documents/work/rcmail/ROADMAP.md).
3. Review the delivery backlog in [docs/implementation-tickets.md](/C:/Users/ASUS/Documents/work/rcmail/docs/implementation-tickets.md).
4. Start from the backend and infrastructure milestones before touching the frontend.

## Docs

- [PLAN.md](/C:/Users/ASUS/Documents/work/rcmail/PLAN.md)
- [ROADMAP.md](/C:/Users/ASUS/Documents/work/rcmail/ROADMAP.md)
- [implementation-tickets.md](/C:/Users/ASUS/Documents/work/rcmail/docs/implementation-tickets.md)
- [ADR index](/C:/Users/ASUS/Documents/work/rcmail/docs/adr/README.md)

