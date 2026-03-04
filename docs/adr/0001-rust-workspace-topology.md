# ADR 0001: Rust Workspace Topology

- Status: accepted
- Date: 2026-03-15

## Context

The MVP needs fast iteration, clear domain boundaries, and minimal operational overhead. The original blueprint suggested multiple services, but splitting too early would turn the first milestones into service-integration work instead of mail-system work.

## Decision

Use one Rust workspace with:

- one `api` binary
- one `worker` binary
- one shared `core` library crate

The `api` binary owns HTTP, auth, mailbox, draft, attachment, and websocket boundaries. The `worker` binary owns outbound sending, inbound ingestion, indexing, and background processing.

## Consequences

- local debugging stays simple
- internal contracts can evolve without network boundaries
- later service extraction remains possible if operational pressure justifies it
- the MVP avoids premature microservice complexity

