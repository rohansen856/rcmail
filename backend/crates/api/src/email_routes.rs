use actix_web::{delete, get, patch, post, web, HttpRequest, HttpResponse, Responder};
use mongodb::bson::doc;
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::auth::{access_user_id, internal_error, json_error};
use crate::emails;
use rcmail_core::queue::{IndexAction, IndexJob};

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(get_email)
        .service(get_thread)
        .service(patch_email)
        .service(trash_email)
        .service(restore_email)
        .service(spam_email)
        .service(unspam_email)
        .service(delete_email);
}

#[derive(Debug, Deserialize)]
struct EmailPath {
    id: i64,
}

#[derive(Debug, Serialize)]
struct EmailDetail {
    #[serde(flatten)]
    metadata: emails::EmailRecord,
    recipients: Vec<emails::EmailRecipientRecord>,
    labels: Vec<emails::LabelRecord>,
    text_body: String,
    html_body: String,
}

#[derive(Debug, Deserialize)]
struct EmailBodyDoc {
    #[serde(default)]
    text_body: String,
    #[serde(default)]
    html_body: String,
}

#[get("/emails/{id}")]
async fn get_email(
    state: web::Data<AppState>,
    path: web::Path<EmailPath>,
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

    let email = match emails::find_email_by_id(pool, user_id, path.id).await {
        Ok(Some(e)) => e,
        Ok(None) => return json_error(HttpResponse::NotFound(), "email not found"),
        Err(e) => return internal_error(&e.to_string()),
    };

    let recipients = emails::list_email_recipients(pool, email.id)
        .await.unwrap_or_default();

    let labels = emails::list_email_labels(pool, email.id)
        .await.unwrap_or_default();

    let (text_body, html_body) = if let Some(mongo) = &state.mongo {
        let collection = mongo.collection::<EmailBodyDoc>("email_bodies");
        match collection.find_one(doc! { "email_id": email.id }).await {
            Ok(Some(body)) => (body.text_body, body.html_body),
            _ => (String::new(), String::new()),
        }
    } else {
        (String::new(), String::new())
    };

    HttpResponse::Ok().json(EmailDetail {
        metadata: email,
        recipients,
        labels,
        text_body,
        html_body,
    })
}

#[get("/emails/{id}/thread")]
async fn get_thread(
    state: web::Data<AppState>,
    path: web::Path<EmailPath>,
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

    match emails::thread_by_email(pool, user_id, path.id).await {
        Ok(thread) => HttpResponse::Ok().json(thread),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct PatchFlags {
    is_read: Option<bool>,
    is_starred: Option<bool>,
}

#[patch("/emails/{id}")]
async fn patch_email(
    state: web::Data<AppState>,
    path: web::Path<EmailPath>,
    body: web::Json<PatchFlags>,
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

    match emails::update_email_flags(pool, user_id, path.id, body.is_read, body.is_starred).await {
        Ok(true) => {
            let _ = state.index_queue.enqueue(IndexJob {
                email_id: path.id,
                user_id,
                action: IndexAction::Upsert,
            }).await;
            HttpResponse::Ok().json(serde_json::json!({"updated": true}))
        }
        Ok(false) => json_error(HttpResponse::NotFound(), "email not found or no changes"),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[post("/emails/{id}/trash")]
async fn trash_email(
    state: web::Data<AppState>,
    path: web::Path<EmailPath>,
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

    let trash_id = match mailbox_id_by_name(pool, user_id, "trash").await {
        Some(id) => id,
        None => return internal_error("trash mailbox not found"),
    };

    match emails::move_to_mailbox(pool, user_id, path.id, trash_id, true).await {
        Ok(true) => {
            let _ = state.index_queue.enqueue(IndexJob {
                email_id: path.id,
                user_id,
                action: IndexAction::Upsert,
            }).await;
            HttpResponse::Ok().json(serde_json::json!({"moved": "trash"}))
        }
        Ok(false) => json_error(HttpResponse::NotFound(), "email not found"),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[post("/emails/{id}/restore")]
async fn restore_email(
    state: web::Data<AppState>,
    path: web::Path<EmailPath>,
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

    let target = match emails::get_previous_mailbox_id(pool, user_id, path.id).await {
        Ok(Some(id)) => id,
        _ => match emails::inbox_mailbox_id(pool, user_id).await {
            Ok(Some(id)) => id,
            _ => return internal_error("inbox not found"),
        },
    };

    match emails::move_to_mailbox(pool, user_id, path.id, target, false).await {
        Ok(true) => {
            let _ = state.index_queue.enqueue(IndexJob {
                email_id: path.id,
                user_id,
                action: IndexAction::Upsert,
            }).await;
            HttpResponse::Ok().json(serde_json::json!({"restored": true}))
        }
        Ok(false) => json_error(HttpResponse::NotFound(), "email not found"),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[post("/emails/{id}/spam")]
async fn spam_email(
    state: web::Data<AppState>,
    path: web::Path<EmailPath>,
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

    let spam_id = match mailbox_id_by_name(pool, user_id, "spam").await {
        Some(id) => id,
        None => return internal_error("spam mailbox not found"),
    };

    match emails::move_to_mailbox(pool, user_id, path.id, spam_id, true).await {
        Ok(true) => {
            let _ = state.index_queue.enqueue(IndexJob {
                email_id: path.id,
                user_id,
                action: IndexAction::Upsert,
            }).await;
            HttpResponse::Ok().json(serde_json::json!({"moved": "spam"}))
        }
        Ok(false) => json_error(HttpResponse::NotFound(), "email not found"),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[post("/emails/{id}/unspam")]
async fn unspam_email(
    state: web::Data<AppState>,
    path: web::Path<EmailPath>,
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

    let target = match emails::get_previous_mailbox_id(pool, user_id, path.id).await {
        Ok(Some(id)) => id,
        _ => match emails::inbox_mailbox_id(pool, user_id).await {
            Ok(Some(id)) => id,
            _ => return internal_error("inbox not found"),
        },
    };

    match emails::move_to_mailbox(pool, user_id, path.id, target, false).await {
        Ok(true) => {
            let _ = state.index_queue.enqueue(IndexJob {
                email_id: path.id,
                user_id,
                action: IndexAction::Upsert,
            }).await;
            HttpResponse::Ok().json(serde_json::json!({"moved": "inbox"}))
        }
        Ok(false) => json_error(HttpResponse::NotFound(), "email not found"),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[delete("/emails/{id}")]
async fn delete_email(
    state: web::Data<AppState>,
    path: web::Path<EmailPath>,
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

    // Explicit MongoDB body cleanup before SQL cascade
    if let Some(mongo) = &state.mongo {
        let _ = mongo
            .collection::<mongodb::bson::Document>("email_bodies")
            .delete_one(doc! { "email_id": path.id })
            .await;
    }

    match emails::hard_delete_email(pool, user_id, path.id).await {
        Ok(true) => {
            let _ = state.index_queue.enqueue(IndexJob {
                email_id: path.id,
                user_id,
                action: IndexAction::Delete,
            }).await;
            HttpResponse::Ok().json(serde_json::json!({"deleted": true}))
        }
        Ok(false) => json_error(HttpResponse::NotFound(), "email not found"),
        Err(e) => internal_error(&e.to_string()),
    }
}

async fn mailbox_id_by_name(pool: &sqlx::PgPool, user_id: i64, name: &str) -> Option<i64> {
    sqlx::query_scalar("SELECT id FROM mailboxes WHERE user_id = $1 AND name = $2")
        .bind(user_id)
        .bind(name)
        .fetch_optional(pool)
        .await
        .unwrap_or(None)
}

#[cfg(test)]
mod tests {
    use crate::db;
    use crate::emails::{self, insert_email, DeliveryStatus};
    use sqlx::PgPool;

    const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

    #[sqlx::test(migrations = "../../migrations")]
    async fn patch_mark_read(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let inbox_id = emails::inbox_mailbox_id(&pool, user.id).await.unwrap().unwrap();

        let email = insert_email(
            &pool, user.id, inbox_id, "Test", "<m@r>", "", "", false,
            DeliveryStatus::Sent,
        ).await.unwrap();
        emails::update_email_flags(&pool, user.id, email.id, Some(false), None).await.unwrap();

        let email = emails::find_email_by_id(&pool, user.id, email.id).await.unwrap().unwrap();
        assert!(!email.is_read);

        emails::update_email_flags(&pool, user.id, email.id, Some(true), None).await.unwrap();

        let updated = emails::find_email_by_id(&pool, user.id, email.id)
            .await.unwrap().unwrap();
        assert!(updated.is_read);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn trash_and_restore(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let inbox_id = emails::inbox_mailbox_id(&pool, user.id).await.unwrap().unwrap();
        let trash_id = super::mailbox_id_by_name(&pool, user.id, "trash").await.unwrap();

        let email = insert_email(
            &pool, user.id, inbox_id, "To trash", "<t@r>", "", "", false,
            DeliveryStatus::Sent,
        ).await.unwrap();

        emails::move_to_mailbox(&pool, user.id, email.id, trash_id, true).await.unwrap();
        let trashed = emails::find_email_by_id(&pool, user.id, email.id).await.unwrap().unwrap();
        assert_eq!(trashed.mailbox_id, trash_id);

        let prev = emails::get_previous_mailbox_id(&pool, user.id, email.id).await.unwrap().unwrap();
        assert_eq!(prev, inbox_id);

        emails::move_to_mailbox(&pool, user.id, email.id, prev, false).await.unwrap();
        let restored = emails::find_email_by_id(&pool, user.id, email.id).await.unwrap().unwrap();
        assert_eq!(restored.mailbox_id, inbox_id);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn hard_delete_removes_email(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let inbox_id = emails::inbox_mailbox_id(&pool, user.id).await.unwrap().unwrap();

        let email = insert_email(
            &pool, user.id, inbox_id, "Delete me", "<d@r>", "", "", false,
            DeliveryStatus::Sent,
        ).await.unwrap();

        let deleted = emails::hard_delete_email(&pool, user.id, email.id).await.unwrap();
        assert!(deleted);

        let gone = emails::find_email_by_id(&pool, user.id, email.id).await.unwrap();
        assert!(gone.is_none());
    }

    async fn seed_user(pool: &PgPool, email: &str) -> db::UserRecord {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");
        db::create_user_with_mailboxes(pool, email, &password_hash, &DEFAULT_MAILBOXES)
            .await.expect("seed user should be created")
    }
}
