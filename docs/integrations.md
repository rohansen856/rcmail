# Third-Party Integrations

RCMail relies on a carefully selected combination of specialized third-party software to handle specific data shapes and protocols. This document outlines the purpose, configuration, and integration points for each major external system.

## 1. PostgreSQL
PostgreSQL is the absolute source of truth for **relational entity data**.

- **Purpose**: Tracks structured objects such as Users, Labels, Mailboxes, and Draft/Email metadata (Sender, Date, Statuses, UUIDs).
- **Integration**: The Rust backend communicates with PostgreSQL asynchronously via the `sqlx` crate, utilizing compile-time checked queries and connection pooling.
- **Why?**: Strong consistency, deep support for foreign key cascades, and predictable relational modeling.
- **Data Persistence**: Data lives inside isolated Docker persistent volume mounts for local development.

## 2. MongoDB
MongoDB handles raw **document data**.

- **Purpose**: Stores the potentially massive freeform contents of emails, primarily `text_body`, `html_body`, and the raw parsed `headers` from incoming MIME structures.
- **Integration**: Accessed via official Rust MongoDB drivers (`mongodb` crate) on a dedicated TCP connection.
- **Why?**: Prevents bloat within Postgres. Flexible schema allows arbitrary parsed header trees or irregular encodings to be dumped without strict column definition limits.

## 3. MinIO
MinIO provides **object storage**.

- **Purpose**: Saves all binary files attached to an email draft (outbound) or parsed from a raw inbound email body (inbound).
- **Integration**: S3 compatible HTTP APIs via the `aws-sdk-s3` crate. Path structure is explicitly defined as `/user_id/draft_id_or_email_id/filename`.
- **Why?**: Decouples heavy binaries from the application state, enabling stateless API pods and predictable HTTP chunk streaming.

## 4. Redis
Redis operates as a high-throughput **Job Queue** and **Message Broker**.

- **Purpose**: Passes state instructions between the stateless HTTP API (`api` crate) and the heavy-lifting background jobs (`worker` crate). Also manages Pub/Sub notifications for client websockets (e.g. updating a browser UI immediately when an email arrives).
- **Integration**: Using `deadpool-redis` or `redis-rs` crates. Specifically relies heavily upon `BRPOP` for thread coordination of incoming jobs and lists.
- **Why?**: Minimal latency. Immediate durability is not required for real-time pub/sub, but queue definitions enable retryability when SMTP connections fail.

## 5. Postfix
Postfix is our single **SMTP gateway**.

- **Purpose OUTBOUND**: Rust constructs an RFC 5322 MIME message, injects it into Postfix via the local SMTP submission port, and Postfix negotiates delivery TLS, retry lifecycles, and DNS/DKIM/SPF adherence on the public internet.
- **Purpose INBOUND**: Listens statically on public IPs for connections from foreign servers attempting to email `@rcmail.local` users.
- **Integration**: Rust handles outbound via SMTP (`lettre` crate). Inbound is routed via transport pipes locally calling a helper Bash script (`rcmail-ingest.sh`) that intercepts the raw `.eml` payload and forwards it immediately to MinIO and Redis.
- **Why?**: SMTP error handling, retry pooling, routing mapping, and TLS negotiation are notoriously difficult to implement securely from scratch.

## 6. SpamAssassin
SpamAssassin represents our **Security and Ingestion Filter**.

- **Purpose**: Reviews inbound connections to provide probabilistic threat analysis against phishing or malware.
- **Integration**: Integrated exclusively via the `spamd` protocol locally on port `783`. The Rust Worker reads the inbound payload streamed from MinIO and passes it chunk-by-chunk to SpamAssassin. SpamAssassin replies with a score integer and matching heuristic rules.
- **Why?**: Industry standard anti-spam system with constantly updating rulesets without requiring external SaaS API keys for MVP.

## 7. Elasticsearch (Deferred Architecture)
Elasticsearch will be standard for **Index Querying**.

- **Purpose**: Enables search querying over potentially millions of emails spanning arbitrary strings across headers, tags, plain text, and HTML variants within ~1 second flat.
- **Integration**: To be wired up through Redis via an indexing queue. When the Worker finishes writing an Email metadata record to Postgres, it triggers a background index update matching the UUID to Elastic indices.
- **Why?**: Raw full-text fuzzy queries over distributed strings are incredibly poor performing inside MongoDB or Postgres at web scale.
