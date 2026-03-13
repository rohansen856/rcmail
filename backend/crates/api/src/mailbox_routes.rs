use actix_web::{get, web, HttpRequest, HttpResponse, Responder};
use serde::Deserialize;

use crate::app::AppState;
use crate::auth::{access_user_id, internal_error, json_error};
use crate::emails;

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list_mailbox_emails).service(get_mailbox_counts);
}

#[derive(Debug, Deserialize)]
struct MailboxPath {
    name: String,
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    cursor_ts: Option<String>,
    cursor_id: Option<i64>,
    limit: Option<i64>,
}

#[get("/mailboxes/{name}/emails")]
async fn list_mailbox_emails(
    state: web::Data<AppState>,
    path: web::Path<MailboxPath>,
    query: web::Query<ListQuery>,
    request: HttpRequest,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => return json_error(HttpResponse::ServiceUnavailable(), "database not configured"),
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(id) => id,
        Err(response) => return response,
    };

    let mailbox_id: Option<i64> =
        sqlx::query_scalar("SELECT id FROM mailboxes WHERE user_id = $1 AND name = $2")
            .bind(user_id)
            .bind(&path.name)
            .fetch_optional(pool)
            .await
            .unwrap_or(None);

    let mailbox_id = match mailbox_id {
        Some(id) => id,
        None => return json_error(HttpResponse::NotFound(), "mailbox not found"),
    };

    let limit = query.limit.unwrap_or(25).min(100).max(1);
    let cursor = match (&query.cursor_ts, query.cursor_id) {
        (Some(ts), Some(id)) => Some((ts.clone(), id)),
        _ => None,
    };

    match emails::list_emails_by_mailbox(pool, user_id, mailbox_id, cursor, limit).await {
        Ok(items) => HttpResponse::Ok().json(items),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[get("/mailboxes/{name}/counts")]
async fn get_mailbox_counts(
    state: web::Data<AppState>,
    path: web::Path<MailboxPath>,
    request: HttpRequest,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => return json_error(HttpResponse::ServiceUnavailable(), "database not configured"),
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(id) => id,
        Err(response) => return response,
    };

    let mailbox_id: Option<i64> =
        sqlx::query_scalar("SELECT id FROM mailboxes WHERE user_id = $1 AND name = $2")
            .bind(user_id)
            .bind(&path.name)
            .fetch_optional(pool)
            .await
            .unwrap_or(None);

    let mailbox_id = match mailbox_id {
        Some(id) => id,
        None => return json_error(HttpResponse::NotFound(), "mailbox not found"),
    };

    match emails::mailbox_counts(pool, user_id, mailbox_id).await {
        Ok(counts) => HttpResponse::Ok().json(counts),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use crate::db;
    use crate::emails::{insert_email, DeliveryStatus};
    use sqlx::PgPool;

    const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

    #[sqlx::test(migrations = "../../migrations")]
    async fn list_inbox_returns_paginated_emails(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let inbox_id = crate::emails::inbox_mailbox_id(&pool, user.id)
            .await.unwrap().unwrap();

        for i in 1..=3 {
            insert_email(
                &pool, user.id, inbox_id, &format!("Email {i}"),
                &format!("<msg-{i}@rcmail.local>"), "", "", false,
                DeliveryStatus::Sent,
            ).await.unwrap();
        }

        let page1 =
            crate::emails::list_emails_by_mailbox(&pool, user.id, inbox_id, None, 2).await.unwrap();
        assert_eq!(page1.len(), 2);

        let last = &page1[1];
        let page2 = crate::emails::list_emails_by_mailbox(
            &pool, user.id, inbox_id,
            Some((last.created_at.clone(), last.id)), 2,
        ).await.unwrap();
        assert_eq!(page2.len(), 1);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn mailbox_counts_returns_total_and_unread(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let inbox_id = crate::emails::inbox_mailbox_id(&pool, user.id).await.unwrap().unwrap();

        let e1 = insert_email(
            &pool, user.id, inbox_id, "Unread", "<unread@r>", "", "", false,
            DeliveryStatus::Sent,
        ).await.unwrap();

        insert_email(
            &pool, user.id, inbox_id, "Read", "<read@r>", "", "", false,
            DeliveryStatus::Sent,
        ).await.unwrap();

        crate::emails::update_email_flags(&pool, user.id, e1.id, Some(false), None).await.unwrap();

        let counts = crate::emails::mailbox_counts(&pool, user.id, inbox_id).await.unwrap();
        assert_eq!(counts.total, 2);
        assert_eq!(counts.unread, 1);
    }

    async fn seed_user(pool: &PgPool, email: &str) -> db::UserRecord {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");
        db::create_user_with_mailboxes(pool, email, &password_hash, &DEFAULT_MAILBOXES)
            .await.expect("seed user should be created")
    }
}
