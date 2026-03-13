use actix_web::{delete, get, post, web, HttpRequest, HttpResponse, Responder};
use serde::Deserialize;

use crate::app::AppState;
use crate::auth::{access_user_id, internal_error, json_error};
use crate::emails;

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(create_label)
        .service(list_labels)
        .service(delete_label)
        .service(assign_label)
        .service(remove_label);
}

#[derive(Debug, Deserialize)]
struct CreateLabelRequest {
    name: String,
    color: Option<String>,
}

#[post("/labels")]
async fn create_label(
    state: web::Data<AppState>,
    body: web::Json<CreateLabelRequest>,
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

    if body.name.trim().is_empty() {
        return json_error(HttpResponse::BadRequest(), "name is required");
    }

    let color = body.color.as_deref().unwrap_or("#6366f1");

    match emails::create_label(pool, user_id, body.name.trim(), color).await {
        Ok(label) => HttpResponse::Created().json(label),
        Err(e) => {
            if e.to_string().contains("duplicate key") {
                json_error(HttpResponse::Conflict(), "label already exists")
            } else {
                internal_error(&e.to_string())
            }
        }
    }
}

#[get("/labels")]
async fn list_labels(
    state: web::Data<AppState>,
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

    match emails::list_labels(pool, user_id).await {
        Ok(labels) => HttpResponse::Ok().json(labels),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct LabelPath {
    id: i64,
}

#[delete("/labels/{id}")]
async fn delete_label(
    state: web::Data<AppState>,
    path: web::Path<LabelPath>,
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

    match emails::delete_label(pool, user_id, path.id).await {
        Ok(true) => HttpResponse::Ok().json(serde_json::json!({"deleted": true})),
        Ok(false) => json_error(HttpResponse::NotFound(), "label not found"),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct EmailLabelPath {
    email_id: i64,
    label_id: i64,
}

#[post("/emails/{email_id}/labels/{label_id}")]
async fn assign_label(
    state: web::Data<AppState>,
    path: web::Path<EmailLabelPath>,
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

    match emails::assign_label(pool, user_id, path.email_id, path.label_id).await {
        Ok(true) => HttpResponse::Ok().json(serde_json::json!({"assigned": true})),
        Ok(false) => json_error(HttpResponse::NotFound(), "email or label not found"),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[delete("/emails/{email_id}/labels/{label_id}")]
async fn remove_label(
    state: web::Data<AppState>,
    path: web::Path<EmailLabelPath>,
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

    match emails::remove_label(pool, user_id, path.email_id, path.label_id).await {
        Ok(true) => HttpResponse::Ok().json(serde_json::json!({"removed": true})),
        Ok(false) => json_error(HttpResponse::NotFound(), "email or label not found"),
        Err(e) => internal_error(&e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use crate::db;
    use crate::emails::{self, insert_email, DeliveryStatus};
    use sqlx::PgPool;

    const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

    #[sqlx::test(migrations = "../../migrations")]
    async fn create_and_list_labels(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;

        emails::create_label(&pool, user.id, "urgent", "#ef4444").await.unwrap();
        emails::create_label(&pool, user.id, "work", "#3b82f6").await.unwrap();

        let labels = emails::list_labels(&pool, user.id).await.unwrap();
        assert_eq!(labels.len(), 2);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn assign_and_remove_label(pool: PgPool) {
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let inbox_id = emails::inbox_mailbox_id(&pool, user.id).await.unwrap().unwrap();

        let email = insert_email(
            &pool, user.id, inbox_id, "Labeled", "<l@r>", "", "", false,
            DeliveryStatus::Sent,
        ).await.unwrap();

        let label = emails::create_label(&pool, user.id, "important", "#eab308").await.unwrap();

        let assigned = emails::assign_label(&pool, user.id, email.id, label.id).await.unwrap();
        assert!(assigned);

        let labels = emails::list_email_labels(&pool, email.id).await.unwrap();
        assert_eq!(labels.len(), 1);

        let removed = emails::remove_label(&pool, user.id, email.id, label.id).await.unwrap();
        assert!(removed);

        let labels = emails::list_email_labels(&pool, email.id).await.unwrap();
        assert_eq!(labels.len(), 0);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn label_ownership_prevents_cross_account(pool: PgPool) {
        let alice = seed_user(&pool, "alice@rcmail.local").await;
        let bob = seed_user(&pool, "bob@rcmail.local").await;

        let inbox_id = emails::inbox_mailbox_id(&pool, alice.id).await.unwrap().unwrap();
        let email = insert_email(
            &pool, alice.id, inbox_id, "Alice's", "<a@r>", "", "", false,
            DeliveryStatus::Sent,
        ).await.unwrap();

        let bob_label = emails::create_label(&pool, bob.id, "bobs-label", "#000").await.unwrap();

        let result = emails::assign_label(&pool, alice.id, email.id, bob_label.id).await.unwrap();
        assert!(!result);
    }

    async fn seed_user(pool: &PgPool, email: &str) -> db::UserRecord {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");
        db::create_user_with_mailboxes(pool, email, &password_hash, &DEFAULT_MAILBOXES)
            .await.expect("seed user should be created")
    }
}
