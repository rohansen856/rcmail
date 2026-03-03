# Complete MVP blueprint for a Gmail-like system** using stack:

* Frontend: **Next.js**
* Backend: **Rust**
* DB: **PostgreSQL + MongoDB**
* Object storage: **MinIO**
* Search: **Elasticsearch**
* Pub/Sub + queues: **Redis**
* SMTP: **Postfix**
* IMAP: **Dovecot**
* Spam filtering: **SpamAssassin**
* Containerization: **Docker**
* Reverse proxy: **Nginx**

---

# 1. System Goals

### Functional goals

Users should be able to:

* register/login
* send email
* receive email
* view inbox
* view threaded conversations
* search emails
* add labels
* mark read/unread
* star emails
* attach files
* view spam folder
* delete emails

---

### Non-functional goals

For MVP:

* <200ms inbox load
* <1s search
* horizontal scalability
* async email processing
* eventual consistency for indexing

---

# 2. High-Level Architecture

```
                    INTERNET
                        |
                     NGINX
                        |
                  +-----------+
                  | Next.js   |
                  | Frontend  |
                  +-----+-----+
                        |
                        v
                +--------------+
                | Rust API     |
                | Gateway      |
                +------+-------+
                       |
      +----------------+----------------+
      |                |                |
      v                v                v
 PostgreSQL        MongoDB        Elasticsearch
 (metadata)        (email body)      (search)

      |
      v
     MinIO
 (attachments)

      |
      v
     Redis
 (pub/sub + queues)

MAIL INFRASTRUCTURE
---------------------------------

SMTP  -> Postfix
IMAP  -> Dovecot
Spam  -> SpamAssassin
```

---

# 3. Mail Flow (Core Concept)

Understanding this pipeline is critical.

### Sending Email

```
User Compose Email
      |
      v
Frontend → Rust API
      |
      v
Store metadata (Postgres)
Store body (MongoDB)
Store attachments (MinIO)
      |
      v
Push job → Redis Queue
      |
      v
Mail worker
      |
      v
Postfix SMTP
      |
      v
Internet / recipient server
```

---

### Receiving Email

```
External mail server
      |
      v
Postfix SMTP
      |
      v
SpamAssassin
      |
      v
Mail ingestion worker
      |
      v
Store mail in DB
      |
      v
Index → Elasticsearch
      |
      v
Notify user → Redis pubsub
```

---

# 4. Frontend Architecture

Using **Next.js App Router**

### Folder structure

```
frontend/
 ├ app
 │ ├ inbox
 │ ├ mail/[id]
 │ ├ compose
 │ ├ sent
 │ ├ spam
 │ └ trash
 │
 ├ components
 │ ├ mail-list
 │ ├ mail-thread
 │ ├ compose-editor
 │ └ sidebar
 │
 ├ hooks
 ├ store
 └ services
```

---

### Important UI components

Inbox list

```
subject
sender
preview
timestamp
labels
```

Thread view

```
message list
reply editor
attachments
```

Compose window

```
To
Cc
Subject
Rich text body
Attachments
```

---

### Libraries

* UI → Tailwind
* editor → TipTap
* data fetching → Tanstack Query
* state → Zustand
* websocket client

---

# 5. Rust Backend Architecture

Framework recommendation:

* **Actix Web**

Services:

```
api-gateway
mail-service
auth-service
search-service
attachment-service
worker-service
```

---

### Suggested folder structure

```
backend/

src/
 ├ api
 │ ├ auth
 │ ├ mail
 │ ├ search
 │ └ label
 │
 ├ services
 │ ├ mail_service
 │ ├ search_service
 │ └ notification_service
 │
 ├ workers
 │ ├ mail_sender
 │ ├ mail_ingest
 │ └ indexer
 │
 ├ db
 │ ├ postgres
 │ └ mongo
 │
 └ models
```

---

# 6. Database Design

## PostgreSQL (metadata)

Tables:

### users

```
id
email
password_hash
created_at
```

---

### mailboxes

```
id
user_id
type (inbox, sent, spam, trash)
```

---

### emails

```
id
thread_id
sender_id
subject
created_at
has_attachment
```

---

### email_recipients

```
email_id
recipient_id
type (to, cc, bcc)
```

---

### labels

```
id
user_id
name
color
```

---

### email_labels

```
email_id
label_id
```

---

# 7. MongoDB (Email Content)

Store large bodies separately.

Example document:

```
{
  _id: ObjectId,
  email_id: UUID,
  text_body: "...",
  html_body: "...",
  headers: {...}
}
```

Why Mongo?

* large document storage
* flexible schema

---

# 8. Object Storage (Attachments)

Using **MinIO**

Structure:

```
attachments/
   user_id/
       email_id/
            file1.pdf
            image.png
```

Metadata stored in Postgres.

---

# 9. Search System

Using **Elasticsearch**

Indexed fields:

```
subject
sender
recipient
body
labels
timestamp
```

Example query:

```
from:john
subject:meeting
has:attachment
```

Indexing worker reads from Redis queue.

---

# 10. Pub/Sub and Queues

Using **Redis**

Queues:

```
email_send_queue
email_ingest_queue
email_index_queue
notification_queue
```

Pub/Sub channels:

```
user_notifications
new_mail
mail_status
```

---

# 11. SMTP Server

Using **Postfix**

Responsibilities:

* email delivery
* queue retry
* routing

Config includes:

```
TLS
SPF
DKIM
DMARC
```

---

# 12. IMAP Server

Using **Dovecot**

Allows:

* external clients
* Thunderbird
* Apple Mail
* Outlook

to connect to your mail server.

---

# 13. Spam Filtering

Using **SpamAssassin**

Pipeline:

```
SMTP → SpamAssassin → inbox/spam
```

---

# 14. Realtime Notifications

When email arrives:

```
worker → redis pubsub
frontend websocket → update inbox
```

User sees email instantly.

---

# 15. Threading Algorithm

Emails grouped using:

```
Message-ID
In-Reply-To
References
```

Thread id generated from root message.

---

# 16. Security

Authentication

```
JWT
refresh tokens
```

Encryption

```
TLS
password hashing (argon2)
```

Email security

```
DKIM
SPF
DMARC
```

---

# 17. Deployment Architecture

Using **Docker**

Services:

```
frontend
backend
postgres
mongodb
minio
redis
elasticsearch
postfix
dovecot
spamassassin
nginx
```

---

# 18. Minimum Hardware Requirements (Local)

For development:

```
CPU: 4 cores
RAM: 16GB
Storage: 100GB
```

Elastic + Mongo + Postgres are heavy.

---

# 19. Future Improvements

Later you could add:

* distributed mail storage
* sharded inbox
* ML spam detection
* Gmail-style smart categories
* distributed search
* CRDT offline sync
