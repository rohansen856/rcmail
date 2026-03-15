# RCMail Documentation

Welcome to the internal documentation hub for **RCMail**, a modern, lightweight, fast email client and distributed server API built in Rust, Postgres, and Next.js.

These documents serve to orient anyone working with the platform—whether a non-technical end-user, a backend developer, or a system architect optimizing the data queues.

## Table of Contents

| Subject | Description |
|---|---|
| 📖 [User Guide](./user-guide.md) | A complete beginner's guide detailing how the Email web client functions. Explains user features like Drafts, Mailing, Attachments, and Labels without assuming programming expertise. |
| 🧑‍💻 [Setup Instructions](./setup-instructions.md) | The starting point for Developers. Explains how to spin up PostgreSQL, MongoDB, Redis, and MinIO via Docker Compose, set Environment Variables, and rapidly deploy the Rust backend server on a bare-metal local machine. |
| 🏗️ [System Architecture](./architecture.md) | A high-level view of the application footprint. Explains how the stateless `api` crate delegates long-running tasks via Redis to the async `worker` crate, which coordinates with MinIO, PostgreSQL, MongoDB, Postfix, and SpamAssassin. |
| 🔌 [API Design](./api-design.md) | A comprehensive specification mapping out the standard, protected RESTful Endpoints inside the backend API Gateway. Outlines endpoints for Mailboxes, Custom Labels, Emails, Auth Tokens, and Pagination boundaries. |
| 🤝 [Third-Party Integrations](./integrations.md) | Defines the "why and how" regarding the specialized external technologies RCMail employs out of the box, including SpamAssassin scoring methodologies, internal Postfix connections, and MinIO S3 object isolation boundaries. |
| 🛠️ [Guidelines](./guidelines.md) | Contributor and Engineering agreements, capturing rules around `tokio` thread usage, `sqlx` snapshot testing requirements, database idempotency, state isolation, and source code management. |
| 🗺️ [Implementation Tickets](./implementation-tickets.md) | The living, tactical timeline capturing current software progression across the product. Highlights features currently implemented vs those slated for future milestones (e.g., Elasticsearch search aggregation). |

## About the System
RCMail was born explicitly to prioritize performance and decoupling, avoiding massive database polling queries in favor of distributed task messaging. It adheres to strict, typed memory-safety practices locally running compiled Rust binaries under horizontal Docker scalability.
