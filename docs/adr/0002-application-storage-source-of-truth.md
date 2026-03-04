# ADR 0002: Application Storage as Source of Truth

- Status: accepted
- Date: 2026-03-15

## Context

The product must support web-first mailbox operations without allowing future compatibility layers to dictate the primary storage model. The main risk is letting an IMAP-oriented store shape the MVP before the application mailbox model is stable.

## Decision

Application-owned storage is canonical:

- Postgres for metadata and mailbox state
- MongoDB for bodies and headers
- MinIO for attachments
- Redis only for job transport and pub/sub
- Elasticsearch only as a derived search index

Dovecot is not in the MVP path. If IMAP is added later, it must synchronize from application state instead of becoming the canonical store.

## Consequences

- mailbox semantics are defined by the application, not by IMAP storage rules
- future IMAP work becomes an adapter problem
- indexing and notifications remain explicitly derived
- inbound and outbound workers can rely on one consistent canonical model

