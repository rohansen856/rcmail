# ADR 0003: Single-Domain, Web-Only MVP

- Status: accepted
- Date: 2026-03-15

## Context

Multi-domain routing and IMAP interoperability materially increase routing, provisioning, compatibility, and testing complexity. They are not required to prove the mail product's core lifecycle.

## Decision

The MVP is:

- single domain only
- web client only
- one mailbox identity per user

Deferred:

- multi-domain support
- aliases
- IMAP interoperability

## Consequences

- address routing remains simple in the first release
- inbox behavior is optimized for the web client first
- Dovecot and client compatibility are kept out of the critical path

