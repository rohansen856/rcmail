use actix_web::{post, web, HttpRequest, HttpResponse, Responder};
use serde::Serialize;
use uuid::Uuid;

use crate::app::AppState;
use crate::attachments;
use crate::auth::{access_user_id, internal_error, json_error};
use crate::drafts;
use crate::emails::{self, DeliveryStatus, EmailRecord};
use crate::queue::SendJob;

#[derive(Debug, Serialize, PartialEq, Eq)]
struct SendResponse {
    id: i64,
    subject: String,
    delivery_status: String,
    has_attachment: bool,
    message_id: String,
    recipients: RecipientsResponse,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct RecipientsResponse {
    to: Vec<String>,
    cc: Vec<String>,
    bcc: Vec<String>,
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(send_draft_handler);
}

#[post("/drafts/{draft_id}/send")]
async fn send_draft_handler(
    state: web::Data<AppState>,
    request: HttpRequest,
    path: web::Path<i64>,
) -> impl Responder {
    let user_id = match access_user_id(&state, &request) {
        Ok(id) => id,
        Err(response) => return response,
    };

    let pool = match &state.db {
        Some(pool) => pool,
        None => return internal_error("database not available"),
    };

    let draft_id = path.into_inner();

    // Load the draft and verify ownership
    let draft = match drafts::get_draft(pool, user_id, draft_id).await {
        Ok(Some(draft)) => draft,
        Ok(None) => {
            return json_error(HttpResponse::NotFound(), "draft not found");
        }
        Err(_) => return internal_error("failed to load draft"),
    };

    // Validate: need at least one "to" recipient
    if draft.to_recipients.is_empty() {
        return json_error(
            HttpResponse::BadRequest(),
            "at least one to-recipient is required",
        );
    }

    // Validate: need a non-empty subject
    if draft.subject.trim().is_empty() {
        return json_error(HttpResponse::BadRequest(), "subject is required");
    }

    // Lookup the sent mailbox
    let sent_mailbox_id = match emails::sent_mailbox_id(pool, user_id).await {
        Ok(Some(id)) => id,
        Ok(None) => return internal_error("sent mailbox not found"),
        Err(_) => return internal_error("failed to lookup sent mailbox"),
    };

    // Check if draft has attachments
    let attachment_records = match attachments::list_draft_attachments(pool, user_id, draft_id).await
    {
        Ok(records) => records,
        Err(_) => return internal_error("failed to load attachments"),
    };
    let has_attachment = !attachment_records.is_empty();

    // Generate RFC Message-ID and thread ID
    let message_id = generate_message_id(&state.config.mail_domain);
    let thread_id = message_id.clone();

    // Insert the email record into the sent mailbox
    let email = match emails::insert_email(
        pool,
        user_id,
        sent_mailbox_id,
        &draft.subject,
        &message_id,
        "",
        &thread_id,
        has_attachment,
        DeliveryStatus::Accepted,
    )
    .await
    {
        Ok(email) => email,
        Err(_) => return internal_error("failed to create email record"),
    };

    // Build recipient list for insert
    let mut recipient_pairs: Vec<(String, String)> = Vec::new();
    for r in &draft.to_recipients {
        recipient_pairs.push((r.clone(), "to".to_string()));
    }
    for r in &draft.cc_recipients {
        recipient_pairs.push((r.clone(), "cc".to_string()));
    }
    for r in &draft.bcc_recipients {
        recipient_pairs.push((r.clone(), "bcc".to_string()));
    }

    if let Err(_) = emails::insert_email_recipients(pool, email.id, &recipient_pairs).await {
        return internal_error("failed to insert email recipients");
    }

    // Copy draft body to email body store
    if let Err(_) = state
        .draft_body_store
        .copy_as_email_body(draft_id, email.id)
        .await
    {
        return internal_error("failed to copy email body");
    }

    // Reassign attachments from draft to email
    if has_attachment {
        if let Err(_) = emails::reassign_attachments(pool, user_id, draft_id, email.id).await {
            return internal_error("failed to reassign attachments");
        }
    }

    // Delete the draft
    if let Err(_) = drafts::delete_draft(pool, user_id, draft_id).await {
        return internal_error("failed to delete draft");
    }

    // Delete draft body
    if let Err(_) = state.draft_body_store.delete(draft_id).await {
        // Non-critical: the draft is already gone from Postgres
    }

    // Enqueue outbound delivery job
    let job = SendJob {
        job_id: Uuid::new_v4().to_string(),
        email_id: email.id,
        user_id,
        retry_count: 0,
    };
    if let Err(_) = state.send_queue.enqueue(job).await {
        // The email record exists; worst case the worker can pick it up via a sweep.
        // Log and continue.
    }

    HttpResponse::Created().json(map_send_response(
        email,
        draft.to_recipients,
        draft.cc_recipients,
        draft.bcc_recipients,
    ))
}

fn generate_message_id(domain: &str) -> String {
    format!("<{uuid}@{domain}>", uuid = Uuid::new_v4(), domain = domain)
}

fn map_send_response(
    email: EmailRecord,
    to: Vec<String>,
    cc: Vec<String>,
    bcc: Vec<String>,
) -> SendResponse {
    SendResponse {
        id: email.id,
        subject: email.subject,
        delivery_status: email.delivery_status.as_str().to_string(),
        has_attachment: email.has_attachment,
        message_id: email.message_id,
        recipients: RecipientsResponse { to, cc, bcc },
    }
}

#[cfg(test)]
mod tests {
    use actix_web::{http::StatusCode, test, web, App};
    use sqlx::PgPool;
    use std::sync::Arc;

    use rcmail_core::{auth::issue_access_token, AppConfig};

    use crate::app::{app_config, AppState};
    use crate::db;
    use crate::drafts;
    use crate::queue::InMemorySendQueue;

    const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

    #[sqlx::test(migrations = "../../migrations")]
    async fn send_draft_creates_sent_email_and_deletes_draft(pool: PgPool) {
        let config = AppConfig::from_env();
        let queue = Arc::new(InMemorySendQueue::default());
        let state = AppState::new(config.clone(), Some(pool.clone()), None)
            .with_send_queue(queue.clone());

        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let user = seed_user(&pool, "alice@rcmail.local").await;
        let token = access_token(&config, user.id, "alice@rcmail.local");

        // Create a draft with recipients and subject
        let draft = seed_populated_draft(&pool, user.id).await;

        let request = test::TestRequest::post()
            .uri(&format!("/drafts/{}/send", draft.id))
            .insert_header(("Authorization", format!("Bearer {token}")))
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::CREATED);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert_eq!(body["subject"], "Test Subject");
        assert_eq!(body["delivery_status"], "accepted");
        assert_eq!(body["recipients"]["to"][0], "bob@rcmail.local");

        // Draft should be deleted
        let draft_gone = drafts::get_draft(&pool, user.id, draft.id)
            .await
            .expect("draft lookup should succeed");
        assert!(draft_gone.is_none());

        // Queue should have a job
        let jobs = queue.jobs().await;
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].email_id, body["id"].as_i64().unwrap());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn send_draft_rejects_missing_recipients(pool: PgPool) {
        let config = AppConfig::from_env();
        let state = AppState::new(config.clone(), Some(pool.clone()), None);

        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let user = seed_user(&pool, "alice@rcmail.local").await;
        let token = access_token(&config, user.id, "alice@rcmail.local");

        // Create a draft with subject but no recipients
        let drafts_id = drafts::drafts_mailbox_id(&pool, user.id)
            .await
            .unwrap()
            .unwrap();
        let draft = drafts::create_draft(&pool, user.id, drafts_id)
            .await
            .unwrap();
        drafts::update_draft_metadata(
            &pool,
            user.id,
            draft.id,
            &drafts::DraftMetadataPatch {
                subject: Some("Hello".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        let request = test::TestRequest::post()
            .uri(&format!("/drafts/{}/send", draft.id))
            .insert_header(("Authorization", format!("Bearer {token}")))
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert!(body["error"].as_str().unwrap().contains("to-recipient"));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn send_draft_rejects_empty_subject(pool: PgPool) {
        let config = AppConfig::from_env();
        let state = AppState::new(config.clone(), Some(pool.clone()), None);

        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let user = seed_user(&pool, "alice@rcmail.local").await;
        let token = access_token(&config, user.id, "alice@rcmail.local");

        // Create a draft with recipients but no subject
        let drafts_id = drafts::drafts_mailbox_id(&pool, user.id)
            .await
            .unwrap()
            .unwrap();
        let draft = drafts::create_draft(&pool, user.id, drafts_id)
            .await
            .unwrap();
        drafts::update_draft_metadata(
            &pool,
            user.id,
            draft.id,
            &drafts::DraftMetadataPatch {
                to_recipients: Some(vec!["bob@rcmail.local".to_string()]),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        let request = test::TestRequest::post()
            .uri(&format!("/drafts/{}/send", draft.id))
            .insert_header(("Authorization", format!("Bearer {token}")))
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert!(body["error"].as_str().unwrap().contains("subject"));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn send_draft_rejects_nonexistent_draft(pool: PgPool) {
        let config = AppConfig::from_env();
        let state = AppState::new(config.clone(), Some(pool.clone()), None);

        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let user = seed_user(&pool, "alice@rcmail.local").await;
        let token = access_token(&config, user.id, "alice@rcmail.local");

        let request = test::TestRequest::post()
            .uri("/drafts/99999/send")
            .insert_header(("Authorization", format!("Bearer {token}")))
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn send_draft_rejects_other_users_draft(pool: PgPool) {
        let config = AppConfig::from_env();
        let state = AppState::new(config.clone(), Some(pool.clone()), None);

        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let alice = seed_user(&pool, "alice@rcmail.local").await;
        let bob = seed_user(&pool, "bob@rcmail.local").await;
        let bob_token = access_token(&config, bob.id, "bob@rcmail.local");

        // Create alice's draft
        let draft = seed_populated_draft(&pool, alice.id).await;

        // Bob tries to send alice's draft
        let request = test::TestRequest::post()
            .uri(&format!("/drafts/{}/send", draft.id))
            .insert_header(("Authorization", format!("Bearer {bob_token}")))
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn send_draft_enqueues_redis_job(pool: PgPool) {
        let config = AppConfig::from_env();
        let queue = Arc::new(InMemorySendQueue::default());
        let state = AppState::new(config.clone(), Some(pool.clone()), None)
            .with_send_queue(queue.clone());

        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(state))
                .configure(app_config),
        )
        .await;

        let user = seed_user(&pool, "alice@rcmail.local").await;
        let token = access_token(&config, user.id, "alice@rcmail.local");
        let draft = seed_populated_draft(&pool, user.id).await;

        let request = test::TestRequest::post()
            .uri(&format!("/drafts/{}/send", draft.id))
            .insert_header(("Authorization", format!("Bearer {token}")))
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::CREATED);

        let jobs = queue.jobs().await;
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].user_id, user.id);
    }

    async fn seed_populated_draft(
        pool: &PgPool,
        user_id: i64,
    ) -> drafts::DraftMetadata {
        let drafts_id = drafts::drafts_mailbox_id(pool, user_id)
            .await
            .unwrap()
            .unwrap();
        let draft = drafts::create_draft(pool, user_id, drafts_id)
            .await
            .unwrap();
        drafts::update_draft_metadata(
            pool,
            user_id,
            draft.id,
            &drafts::DraftMetadataPatch {
                subject: Some("Test Subject".to_string()),
                to_recipients: Some(vec!["bob@rcmail.local".to_string()]),
                cc_recipients: Some(vec!["carol@rcmail.local".to_string()]),
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .unwrap()
    }

    fn access_token(config: &AppConfig, user_id: i64, email: &str) -> String {
        issue_access_token(config, user_id.to_string(), email).unwrap()
    }

    async fn seed_user(pool: &PgPool, email: &str) -> db::UserRecord {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");
        db::create_user_with_mailboxes(pool, email, &password_hash, &DEFAULT_MAILBOXES)
            .await
            .expect("seed user should be created")
    }
}
