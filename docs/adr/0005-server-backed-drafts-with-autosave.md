# ADR 0005: Server-Backed Drafts with Autosave

- Status: accepted
- Date: 2026-03-15

## Context

Drafts are a required MVP feature. The web app must support resuming compose sessions across reloads and devices without relying on browser-only state.

## Decision

Drafts are first-class server-backed objects with:

- create
- incremental update
- list
- get
- delete

The frontend will autosave draft changes through incremental updates. Sending a draft transitions it into an accepted outbound message without rebuilding it from scratch.

## Consequences

- draft state must be modeled explicitly in canonical storage
- compose behavior can survive reloads and session changes
- attachment handling must work before final send

