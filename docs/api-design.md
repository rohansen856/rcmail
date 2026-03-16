# API Design

This document details the RESTful HTTP API contracts exposed by the RCMail generic backend. The API leverages standard JSON payloads and handles authorization via JWT Access Tokens. 

The API assumes that client requests are routed through standard HTTP verbs (GET, POST, PATCH, DELETE) and uses appropriate HTTP status codes (200, 201, 400, 401, 403, 404, 409, 500) to communicate application states.

## 1. Environment & Global Definitions

- **Content-Type**: All requests supplying body data must include `Content-Type: application/json`.
- **Authorization**: Protected endpoints require the `Authorization` header populated with `Bearer <JWT_TOKEN>`.
- **Pagination**: Paginated endpoints use a cursor-based approach where appropriate, combined with a `limit`.

## 2. Infrastructure Routes
Used primarily by container management systems such as Docker Compose or Kubernetes.

- `GET /` -> Returns domain information.
- `GET /health` -> Returns a simple `200 OK`.
- `GET /ready` -> Returns `200 OK` if the persistent databases (PostgreSQL and MongoDB) are connected and responding.

## 3. Account & Authentication

All account functionality revolves around stateless JSON Web Tokens for API requests, supported by stateful Refresh Sessions in PostgreSQL to manage long-term logins securely.

- `POST /auth/register`: Creates a new user, hashes their password via Argon2, and provisions default mailboxes (`inbox, sent, drafts, spam, trash`).
- `POST /auth/login`: Authenticates a user and returns an Access Token and a persistent Refresh Token.
- `POST /auth/refresh`: Rotates the Refresh Session. The client provides their current Refresh Token, and the server returns a new Access Token and a newly minted Refresh Token.
- `POST /auth/logout`: Revokes the user's Refresh Session in PostgreSQL, terminating their active login mathematically (though short-lived Access Tokens must naturally expire).
- `GET /auth/me`: Retrieves the currently authenticated user's metadata, including initialized mailbox IDs and names.

## 4. Mailbox & Email Listing
Endpoints designed to list received or sent items. 

- `GET /mailboxes/{name}/emails?cursor_ts={timestamp}&cursor_id={id}&limit={number}`: 
  Returns a paginated list of `EmailRecord`s belonging to the named mailbox (e.g., "inbox", "spam").
  - Response entities contain basic metadata, flags, and a short text `snippet` instead of the full body.
  
- `GET /mailboxes/{name}/counts`:
  Returns lightweight counters: `{ "total": X, "unread": Y }`.

## 5. Search
Full-text search powered by Elasticsearch. Queries are scoped strictly to the authenticated user.

- `GET /search?q={query}&mailbox={name}&has_attachment={bool}&from={addr}&limit={number}&offset={number}`:
  Returns a `{ "results": [...EmailRecord], "total": X }` payload. If Elasticsearch is temporarily unavailable, returns `503 Service Unavailable` rather than crashing, ensuring graceful degradation.

## 6. Email Detail & Threads
Endpoints used to view individual messages or trace conversation threads.

- `GET /emails/{id}`:
  Fetches the complete representation of an accepted/sent/received email.
  - Combines metadata and recipients from PostgreSQL.
  - Recursively fetches the full `html_body` and `text_body` documents from MongoDB.
  - Returns linked attachments and applied labels.
  
- `GET /emails/{id}/thread`:
  Groups multiple `EmailRecord`s together into a conversation thread by matching the RFC headers `Message-ID`, `In-Reply-To`, and `References`.

## 7. Draft Creation & Sending
Emails begin their lifecycle as drafts. Drafts support granular partial updates to allow client autosave without overwhelming the network.

- `POST /drafts`: Initializes an empty draft.
- `GET /drafts`: Lists all user's drafts (sorted by newest).
- `GET /drafts/{id}`: Retrieves the full draft including pending body content and uploaded attachments.
- `PATCH /drafts/{id}`: Accepts a partial payload (e.g. updating just the subject, or just the HTML body) and applies it to the draft stores (Postgres and Mongo).
- `DELETE /drafts/{id}`: Discards the draft.

**Sending**:
- `POST /drafts/{id}/send`: 
  The primary transition endpoint. Validates that the draft has a recipient and subject.
  Moves the entity logically to the `Sent` mailbox, drops the Draft references, and enqueues a background delivery Job in Redis. Returns a success status synchronously without waiting for SMTP communication.

## 8. Email State & Lifecycle
Operations to classify, categorize, or delete strictly received/sent emails (not drafts).

- `PATCH /emails/{id}`: Accepts partial updates for boolean flags like `is_read` and `is_starred`.
- `POST /emails/{id}/trash`: Moves the email to the `trash` mailbox.
- `POST /emails/{id}/restore`: Moves the email from trash or spam back to `inbox`.
- `POST /emails/{id}/spam`: Moves the email to the `spam` mailbox.
- `POST /emails/{id}/unspam`: Re-categorizes false-positives and returns them to the `inbox`.
- `DELETE /emails/{id}`: **Hard Delete.** Unrecoverable deletion cascading through PostgreSQL, deleting content from MongoDB, and purging attachments.

## 9. Attachments
Endpoints strictly dealing with file uploads natively hosted in MinIO.

- `POST /drafts/{draft_id}/attachments`: Uploads multipart-form data strictly connected to a specific draft.
- `GET /drafts/{draft_id}/attachments`: Lists attachment metadata currently bound to the draft.
- `GET /attachments/{attachment_id}`: Triggers a direct download stream of the binary contents of the attachment from MinIO to the user.
- `DELETE /attachments/{attachment_id}`: Removes the attachment from the server.

## 10. Labels
User-generated custom categorization (e.g. "Work", "Urgent").

- `POST /labels`: Creates a new global label definition with a custom hexadecimal `color`.
- `GET /labels`: Lists all user-created label definitions.
- `DELETE /labels/{id}`: Deletes the label definition and cascades the deletion to any emails tagged with it.
- `POST /emails/{email_id}/labels/{label_id}`: Assigns an existing label to a specific email.
- `DELETE /emails/{email_id}/labels/{label_id}`: Removes the label assignment.
