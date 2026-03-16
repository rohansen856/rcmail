# System Architecture

This document describes the high-level architecture of the RCMail platform. It is intended for developers, system administrators, and technical contributors who want to understand how the system is structured, how data flows through it, and which technologies are used.

## 1. Overview

RCMail is a modern email server and client platform built to be horizontally scalable and asynchronously driven. The architecture is deeply decoupled, separating the web API from background processing and heavily utilizing specialized databases for different shapes of data.

```text
                    INTERNET
                        |
                     NGINX (Reverse Proxy)
                        |
                  +-----------+
                  | Next.js   |
                  | Frontend  |
                  +-----+-----+
                        |
                        v
                +--------------+
                | Rust API     |
                | (Gateway)    |
                +------+-------+
                       |
      +----------------+----------------+
      |                |                |
      v                v                v
 PostgreSQL        MongoDB        Elasticsearch
 (metadata/       (email bodies/     (search index)
  relational)      headers)

      |
      v
    MinIO
 (attachments)

      |
      v
    Redis
 (job queues, pub/sub)

MAIL INFRASTRUCTURE
---------------------------------

SMTP In/Out  -> Postfix
Spam Filter  -> SpamAssassin
```

## 2. Core Components

### 2.1 Backend Crates (Rust)
The backend is written in Rust to guarantee memory safety, performance, and reliable concurrency. It is divided into an Actix Web HTTP API and an asynchronous worker process.

1. **`rcmail-core`**: Contains shared configuration, telemetry bootstrapping, password hashing, JWT token validation, and common primitive models.
2. **`api`**: The user-facing HTTP gateway. It handles authentication, mailbox CRUD operations, draft management, attachment uploads, and enqueues external delivery requests. Responses are fast because heavy lifting is deferred to the worker.
3. **`worker`**: The background processing engine. It consumes items off Redis queues and executes complex tasks such as MIME email assembly, SMTP submission to Postfix, and inbound email ingestion/parsing.

### 2.2 Relational Data (PostgreSQL)
PostgreSQL acts as the absolute source of truth for all structured metadata, relationships, and user identity.
- **Stored Data**: Users, Mailboxes, Labels, Refresh Sessions, Draft/Email Metadata (Sender, Subject, Delivery Status), and Email-to-Recipient/Label mappings.

### 2.3 Unstructured/Document Data (MongoDB)
Emails inherently have flexible and potentially massive bodies (e.g., deeply nested HTML or plain text).
- **Stored Data**: Raw email body content (`text_body`, `html_body`) and raw HTTP/SMTP headers. This prevents PostgreSQL from bloating due to large text payloads.

### 2.4 Object Storage (MinIO)
MinIO provides an S3-compatible interface for binary blob storage.
- **Stored Data**: User attachments for drafts and sent/received emails. Files are stored as objects, and PostgreSQL retains pointers to their locations.

### 2.5 Mail Infrastructure (Postfix & SpamAssassin)
- **Postfix**: Used exclusively for SMTP protocol compliance. It handles outbound email delivery to the wider internet and accepts inbound connections.
- **SpamAssassin**: Integrated as a `spamd` client. Inbound messages are piped through SpamAssassin to retrieve spam scores before ingestion into the user's inbox.

### 2.6 Distributed Queueing (Redis)
RCMail relies on Redis for high-throughput, asynchronous communication between the HTTP API and the worker processes.
- **Queues**: `email_send_queue`, `email_ingest_queue`.
- **Pub/Sub**: Used for real-time websocket pushes to notify frontend clients of new emails without polling.

### 2.7 Search Engine (Elasticsearch)
Elasticsearch acts as an eventually consistent secondary read model. The ingest worker forwards persisted emails to Elasticsearch to enable lightning-fast, full-text search across massive mailboxes. If Elasticsearch goes down, the system degrades gracefully without breaking core mailbox functionality.

## 3. Core Data Flows

### 3.1 Outbound Email (Sending)
1. **Frontend** autosaves a Draft via `PATCH /drafts/{id}`. Metadata updates in Postgres, bodies update in Mongo, attachments in MinIO.
2. User clicks **Send** (`POST /drafts/{id}/send`).
3. The **API** guarantees validity, generates a canonical `Message-ID`, creates an Email record in Postgres mapped to the `Sent` mailbox, deletes the Draft, and pushes a Job to Redis.
4. The **Worker** pops the Job from Redis.
5. The Worker fetches records from Postgres/Mongo, builds a raw RFC 5322 MIME message, and submits it to **Postfix**.
6. Postfix attempts delivery. The Worker updates the Postgres `delivery_status` to `sent` or `failed`.

### 3.2 Inbound Email (Ingestion)
1. **Postfix** receives an SMTP message from the internet aimed at `*@rcmail.local`.
2. Postfix pipes the message locally via a transport map to an ingest bash script.
3. The script uploads the raw `.eml` payload to **MinIO** and pushes a pointer Job to **Redis** (`email_ingest_queue`).
4. The **Worker** picks up the Job, streams the raw payload from MinIO, and queries **SpamAssassin** for a threat score.
5. The Worker parses the MIME tree, extracts headers, attachments, and text/html boundaries.
6. The Worker persists metadata to **Postgres** (Inbox or Spam mailbox), bodies to **Mongo**, and attachments to **MinIO**.
7. The API/Worker enqueues an `IndexJob` and publishes a `NotificationEvent` to **Redis**, triggering Elasticsearch ingestion and real-time client updates.

## 4. Design Principles
- **Async First**: No HTTP request should intentionally block on SMTP handshakes, MIME assembly, or deep text analysis.
- **Storage Segregation**: Relational data, document data, binary objects, and search indexes belong in purpose-built data stores.
- **Application Canonicality**: Dovecot / IMAP folders are not the source of truth; Postgres is. The internal UUID is canonical, while the RFC `Message-ID` is treated as a routing property.
