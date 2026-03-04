# ADR 0004: Local Delivery and Immediate Sent Visibility

- Status: accepted
- Date: 2026-03-15

## Context

The MVP needs a reliable end-to-end message lifecycle without introducing public internet delivery concerns such as DNS records, reputation, or internet-facing SMTP hardening. The user also expects sent mail to appear immediately after send acceptance.

## Decision

For MVP:

- delivery validation is local or controlled-environment only
- sent mail is written to the sender's `sent` mailbox immediately after acceptance
- SMTP completion updates delivery state asynchronously afterward

Deferred:

- public internet delivery
- DKIM, SPF, and DMARC validation as release gates

## Consequences

- product behavior matches the expected mailbox UX
- outbound failures are modeled as delivery-state updates, not as reasons to hide the sent copy
- infrastructure work stays focused on local reliability first

