# Coding and Contribution Guidelines

This document serves as the guide for anyone looking to contribute to RCMail or understand the project's internal development philosophy. The team is dedicated to building a high-performance, maintainable codebase utilizing Rust's robust safety guarantees alongside asynchronous paradigms.

## 1. Rust Conventions

- **Toolchain**: Always use the stable Rust toolchain unless a specific nightly feature is critically required and previously approved.
- **Formatting**: `rustfmt` must be run on all code before a PR is opened. Your editor should be configured to format on save using standard conventions (`cargo fmt --check`).
- **Linting**: We heavily lean on Clippy. Your code must pass `cargo clippy -- -D warnings` without throwing warnings.
- **Data Models**: Use `serde` primarily. Always prefer strong typing (`enum` or typed `struct` variants) over arbitrary string-matching or raw hash maps whenever handling SQL data streams or incoming JSON payloads.

## 2. API Design & Routing

The Actix HTTP server lives inside `backend/crates/api`.

- **Errors**: Routes should organically return standard generic REST responses. All complex operations should be chained into our `RcmailError` variants to gracefully translate to `500 Server Error`, `400 Bad Request`, `401 Unauthorized`, `404 Not Found`, etc. Avoid arbitrary matching inside route handlers; put the logic in the underlying module returning a `Result`.
- **Stateless HTTP**: The API nodes must remain strictly stateless to support horizontal scaling. Any shared states must live in Postgres or Redis.

## 3. Worker & Tasks

Background processing execution logic lives inside `backend/crates/worker`.

- **Async Blockers**: Never introduce synchronous, thread-blocking IO (e.g., standard `std::fs::read` or synchronous HTTP clients) inside the `tokio` asynchronous runtime. This starves the thread pool and crashes the API server load times. Always use asynchronous variants (`tokio::fs::read` or `@tokio/reqwest`).
- **Idempotency**: All background worker executions—such as Postfix Submissions or MinIO attachments fetching—MUST be idempotent. An event that is triggered twice shouldn't fail fatally; it should naturally overwrite or transparently "succeed".

## 4. Testing Philosophy

The platform demands a robust verification suite. We split the tests by boundaries:

- **Logic Testing**: Unit tests should cover generic Rust modules independent of network requests or datastore mocks whenever possible.
- **Database Testing (`sqlx::test`)**: We extensively test database interactions against actual Postgres instances. Do NOT mock SQL strings. The suite requires a live local Postgres server. Because `sqlx::test` automatically provisions temporary rollback schemas over the target database, you cannot run cargo tests multi-threaded unless explicitly verifying safety (`cargo test -- --test-threads=1`).
- **Live Infrastructure Testing**: Extensive test coverage demands interacting with MinIO and Redis during runtime integration tests. In test environments without live MinIO instances, we use fallback In-Memory object stores gracefully.

## 5. Security & Credentials

- Never commit raw secrets (e.g. SMTP Passwords, JWT Signatures, MinIO keys) in the source code.
- Avoid broad permission queries. Queries selecting users, emails, or drafts from PostgreSQL must ALWAYS inject the `user_id` as part of the `WHERE` clause constraint.

## 6. Commit Process

- Keep commits isolated and concise logically. Let commit messages reflect the module changes (e.g., `feat(api): implemented wildcard search for emails`).
- A commit should never leave the codebase broken. Ensure compilation (`cargo check --workspace`) is perfectly green on each discrete commit before pushing.
