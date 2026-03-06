use actix_web::{delete, get, patch, post, web, HttpRequest, HttpResponse, Responder};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::auth::{access_user_id, internal_error, json_error};
use crate::drafts::{self, DraftBody, DraftBodyPatch, DraftMetadata, DraftMetadataPatch};

#[derive(Debug, Deserialize, Serialize)]
pub struct CreateDraftRequest {
    pub subject: Option<String>,
    pub to_recipients: Option<Vec<String>>,
    pub cc_recipients: Option<Vec<String>>,
    pub bcc_recipients: Option<Vec<String>>,
    pub text_body: Option<String>,
    pub html_body: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct UpdateDraftRequest {
    pub subject: Option<String>,
    pub to_recipients: Option<Vec<String>>,
    pub cc_recipients: Option<Vec<String>>,
    pub bcc_recipients: Option<Vec<String>>,
    pub text_body: Option<String>,
    pub html_body: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct DraftSummaryResponse {
    pub id: i64,
    pub mailbox_id: i64,
    pub subject: String,
    pub to_recipients: Vec<String>,
    pub cc_recipients: Vec<String>,
    pub bcc_recipients: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct DraftResponse {
    pub id: i64,
    pub mailbox_id: i64,
    pub subject: String,
    pub to_recipients: Vec<String>,
    pub cc_recipients: Vec<String>,
    pub bcc_recipients: Vec<String>,
    pub text_body: String,
    pub html_body: String,
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(create_draft_handler)
        .service(list_drafts_handler)
        .service(get_draft_handler)
        .service(update_draft_handler)
        .service(delete_draft_handler);
}

#[post("/drafts")]
async fn create_draft_handler(
    state: web::Data<AppState>,
    request: HttpRequest,
    payload: web::Json<CreateDraftRequest>,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(user_id) => user_id,
        Err(response) => return response,
    };
    let mailbox_id = match drafts::drafts_mailbox_id(pool, user_id).await {
        Ok(Some(mailbox_id)) => mailbox_id,
        Ok(None) => return json_error(HttpResponse::NotFound(), "draft mailbox not found"),
        Err(error) => return internal_error(&error.to_string()),
    };

    let created = match drafts::create_draft(pool, user_id, mailbox_id).await {
        Ok(draft) => draft,
        Err(error) => return internal_error(&error.to_string()),
    };

    let metadata =
        match apply_metadata_patch(pool, user_id, created.id, create_patch(&payload)).await {
            Ok(Some(draft)) => draft,
            Ok(None) => return internal_error("draft disappeared during creation"),
            Err(error) => {
                let _ = drafts::delete_draft(pool, user_id, created.id).await;
                return internal_error(&error.to_string());
            }
        };

    let body = match state
        .draft_body_store
        .upsert(
            metadata.id,
            &body_patch(&payload.text_body, &payload.html_body),
        )
        .await
    {
        Ok(body) => body,
        Err(error) => {
            let _ = drafts::delete_draft(pool, user_id, metadata.id).await;
            return internal_error(&error);
        }
    };

    HttpResponse::Created().json(map_draft_response(metadata, body))
}

#[get("/drafts")]
async fn list_drafts_handler(state: web::Data<AppState>, request: HttpRequest) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(user_id) => user_id,
        Err(response) => return response,
    };

    match drafts::list_drafts(pool, user_id).await {
        Ok(drafts) => HttpResponse::Ok().json(
            drafts
                .into_iter()
                .map(map_draft_summary_response)
                .collect::<Vec<_>>(),
        ),
        Err(error) => internal_error(&error.to_string()),
    }
}

#[get("/drafts/{draft_id}")]
async fn get_draft_handler(
    state: web::Data<AppState>,
    request: HttpRequest,
    path: web::Path<i64>,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(user_id) => user_id,
        Err(response) => return response,
    };
    let draft_id = path.into_inner();

    let metadata = match drafts::get_draft(pool, user_id, draft_id).await {
        Ok(Some(draft)) => draft,
        Ok(None) => return json_error(HttpResponse::NotFound(), "draft not found"),
        Err(error) => return internal_error(&error.to_string()),
    };
    let body = match state.draft_body_store.load(draft_id).await {
        Ok(Some(body)) => body,
        Ok(None) => DraftBody::default(),
        Err(error) => return internal_error(&error),
    };

    HttpResponse::Ok().json(map_draft_response(metadata, body))
}

#[patch("/drafts/{draft_id}")]
async fn update_draft_handler(
    state: web::Data<AppState>,
    request: HttpRequest,
    path: web::Path<i64>,
    payload: web::Json<UpdateDraftRequest>,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(user_id) => user_id,
        Err(response) => return response,
    };
    let draft_id = path.into_inner();

    let metadata = match apply_metadata_patch(pool, user_id, draft_id, update_patch(&payload)).await
    {
        Ok(Some(draft)) => draft,
        Ok(None) => return json_error(HttpResponse::NotFound(), "draft not found"),
        Err(error) => return internal_error(&error.to_string()),
    };
    let body_patch = body_patch(&payload.text_body, &payload.html_body);
    let body = match if body_patch == DraftBodyPatch::default() {
        state
            .draft_body_store
            .load(draft_id)
            .await
            .map(|body| body.unwrap_or_default())
    } else {
        state.draft_body_store.upsert(draft_id, &body_patch).await
    } {
        Ok(body) => body,
        Err(error) => return internal_error(&error),
    };

    HttpResponse::Ok().json(map_draft_response(metadata, body))
}

#[delete("/drafts/{draft_id}")]
async fn delete_draft_handler(
    state: web::Data<AppState>,
    request: HttpRequest,
    path: web::Path<i64>,
) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };
    let user_id = match access_user_id(&state, &request) {
        Ok(user_id) => user_id,
        Err(response) => return response,
    };
    let draft_id = path.into_inner();

    match drafts::get_draft(pool, user_id, draft_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return json_error(HttpResponse::NotFound(), "draft not found"),
        Err(error) => return internal_error(&error.to_string()),
    }

    if let Err(error) = state.draft_body_store.delete(draft_id).await {
        return internal_error(&error);
    }

    match drafts::delete_draft(pool, user_id, draft_id).await {
        Ok(true) => HttpResponse::NoContent().finish(),
        Ok(false) => json_error(HttpResponse::NotFound(), "draft not found"),
        Err(error) => internal_error(&error.to_string()),
    }
}

async fn apply_metadata_patch(
    pool: &sqlx::PgPool,
    user_id: i64,
    draft_id: i64,
    patch: DraftMetadataPatch,
) -> Result<Option<DraftMetadata>, sqlx::Error> {
    drafts::update_draft_metadata(pool, user_id, draft_id, &patch).await
}

fn create_patch(payload: &CreateDraftRequest) -> DraftMetadataPatch {
    DraftMetadataPatch {
        subject: payload.subject.clone(),
        to_recipients: payload.to_recipients.clone(),
        cc_recipients: payload.cc_recipients.clone(),
        bcc_recipients: payload.bcc_recipients.clone(),
    }
}

fn update_patch(payload: &UpdateDraftRequest) -> DraftMetadataPatch {
    DraftMetadataPatch {
        subject: payload.subject.clone(),
        to_recipients: payload.to_recipients.clone(),
        cc_recipients: payload.cc_recipients.clone(),
        bcc_recipients: payload.bcc_recipients.clone(),
    }
}

fn body_patch(text_body: &Option<String>, html_body: &Option<String>) -> DraftBodyPatch {
    DraftBodyPatch {
        text_body: text_body.clone(),
        html_body: html_body.clone(),
    }
}

fn map_draft_summary_response(draft: DraftMetadata) -> DraftSummaryResponse {
    DraftSummaryResponse {
        id: draft.id,
        mailbox_id: draft.mailbox_id,
        subject: draft.subject,
        to_recipients: draft.to_recipients,
        cc_recipients: draft.cc_recipients,
        bcc_recipients: draft.bcc_recipients,
    }
}

fn map_draft_response(draft: DraftMetadata, body: DraftBody) -> DraftResponse {
    DraftResponse {
        id: draft.id,
        mailbox_id: draft.mailbox_id,
        subject: draft.subject,
        to_recipients: draft.to_recipients,
        cc_recipients: draft.cc_recipients,
        bcc_recipients: draft.bcc_recipients,
        text_body: body.text_body,
        html_body: body.html_body,
    }
}

#[cfg(test)]
mod tests {
    use actix_web::{http::StatusCode, test, web, App};
    use sqlx::PgPool;

    use rcmail_core::{auth::issue_access_token, AppConfig};

    use crate::app::{app_config, AppState};
    use crate::db;
    use crate::draft_routes::{CreateDraftRequest, UpdateDraftRequest};

    const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

    #[sqlx::test(migrations = "../../migrations")]
    async fn create_and_get_draft_round_trip(pool: PgPool) {
        let config = AppConfig::from_env();
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let access_token = access_token(&config, user.id, &user.email);
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    config.clone(),
                    Some(pool.clone()),
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let create_request = test::TestRequest::post()
            .uri("/drafts")
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .set_json(CreateDraftRequest {
                subject: Some("Roadmap".to_string()),
                to_recipients: Some(vec!["bob@rcmail.local".to_string()]),
                cc_recipients: None,
                bcc_recipients: Some(Vec::new()),
                text_body: Some("Plain body".to_string()),
                html_body: Some("<p>Plain body</p>".to_string()),
            })
            .to_request();
        let create_response = test::call_service(&app, create_request).await;

        assert_eq!(create_response.status(), StatusCode::CREATED);
        let created_body: serde_json::Value = test::read_body_json(create_response).await;
        let draft_id = created_body["id"]
            .as_i64()
            .expect("draft id should be present");

        let get_request = test::TestRequest::get()
            .uri(&format!("/drafts/{draft_id}"))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .to_request();
        let get_response = test::call_service(&app, get_request).await;

        assert_eq!(get_response.status(), StatusCode::OK);
        let get_body: serde_json::Value = test::read_body_json(get_response).await;
        assert_eq!(get_body["subject"], "Roadmap");
        assert_eq!(get_body["text_body"], "Plain body");
        assert_eq!(get_body["html_body"], "<p>Plain body</p>");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn update_draft_merges_partial_body_and_metadata(pool: PgPool) {
        let config = AppConfig::from_env();
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let access_token = access_token(&config, user.id, &user.email);
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    config.clone(),
                    Some(pool.clone()),
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let create_request = test::TestRequest::post()
            .uri("/drafts")
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .set_json(CreateDraftRequest {
                subject: Some("Draft".to_string()),
                to_recipients: None,
                cc_recipients: None,
                bcc_recipients: None,
                text_body: Some("plain".to_string()),
                html_body: Some("<p>plain</p>".to_string()),
            })
            .to_request();
        let create_response = test::call_service(&app, create_request).await;
        let create_body: serde_json::Value = test::read_body_json(create_response).await;
        let draft_id = create_body["id"]
            .as_i64()
            .expect("draft id should be present");

        let update_request = test::TestRequest::patch()
            .uri(&format!("/drafts/{draft_id}"))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .set_json(UpdateDraftRequest {
                subject: Some("Updated draft".to_string()),
                to_recipients: Some(vec!["bob@rcmail.local".to_string()]),
                cc_recipients: None,
                bcc_recipients: None,
                text_body: None,
                html_body: Some("<p>updated</p>".to_string()),
            })
            .to_request();
        let update_response = test::call_service(&app, update_request).await;

        assert_eq!(update_response.status(), StatusCode::OK);
        let update_body: serde_json::Value = test::read_body_json(update_response).await;
        assert_eq!(update_body["subject"], "Updated draft");
        assert_eq!(update_body["text_body"], "plain");
        assert_eq!(update_body["html_body"], "<p>updated</p>");
        assert_eq!(update_body["to_recipients"][0], "bob@rcmail.local");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn list_drafts_returns_only_owned_records(pool: PgPool) {
        let config = AppConfig::from_env();
        let alice = seed_user(&pool, "alice@rcmail.local").await;
        let bob = seed_user(&pool, "bob@rcmail.local").await;
        let alice_token = access_token(&config, alice.id, &alice.email);
        let bob_token = access_token(&config, bob.id, &bob.email);
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    config.clone(),
                    Some(pool.clone()),
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let alice_request = test::TestRequest::post()
            .uri("/drafts")
            .insert_header(("Authorization", format!("Bearer {alice_token}")))
            .set_json(CreateDraftRequest {
                subject: Some("Alice draft".to_string()),
                to_recipients: None,
                cc_recipients: None,
                bcc_recipients: None,
                text_body: None,
                html_body: None,
            })
            .to_request();
        test::call_service(&app, alice_request).await;

        let bob_request = test::TestRequest::post()
            .uri("/drafts")
            .insert_header(("Authorization", format!("Bearer {bob_token}")))
            .set_json(CreateDraftRequest {
                subject: Some("Bob draft".to_string()),
                to_recipients: None,
                cc_recipients: None,
                bcc_recipients: None,
                text_body: None,
                html_body: None,
            })
            .to_request();
        test::call_service(&app, bob_request).await;

        let list_request = test::TestRequest::get()
            .uri("/drafts")
            .insert_header(("Authorization", format!("Bearer {alice_token}")))
            .to_request();
        let list_response = test::call_service(&app, list_request).await;

        assert_eq!(list_response.status(), StatusCode::OK);
        let list_body: serde_json::Value = test::read_body_json(list_response).await;
        let drafts = list_body.as_array().expect("draft list should be an array");

        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0]["subject"], "Alice draft");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn delete_draft_removes_record_and_body(pool: PgPool) {
        let config = AppConfig::from_env();
        let user = seed_user(&pool, "alice@rcmail.local").await;
        let access_token = access_token(&config, user.id, &user.email);
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    config.clone(),
                    Some(pool.clone()),
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let create_request = test::TestRequest::post()
            .uri("/drafts")
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .set_json(CreateDraftRequest {
                subject: Some("Delete me".to_string()),
                to_recipients: None,
                cc_recipients: None,
                bcc_recipients: None,
                text_body: Some("temporary".to_string()),
                html_body: None,
            })
            .to_request();
        let create_response = test::call_service(&app, create_request).await;
        let create_body: serde_json::Value = test::read_body_json(create_response).await;
        let draft_id = create_body["id"]
            .as_i64()
            .expect("draft id should be present");

        let delete_request = test::TestRequest::delete()
            .uri(&format!("/drafts/{draft_id}"))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .to_request();
        let delete_response = test::call_service(&app, delete_request).await;

        assert_eq!(delete_response.status(), StatusCode::NO_CONTENT);

        let get_request = test::TestRequest::get()
            .uri(&format!("/drafts/{draft_id}"))
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .to_request();
        let get_response = test::call_service(&app, get_request).await;

        assert_eq!(get_response.status(), StatusCode::NOT_FOUND);
    }

    fn access_token(config: &AppConfig, user_id: i64, email: &str) -> String {
        issue_access_token(config, user_id.to_string(), email.to_string())
            .expect("access token should be issued")
    }

    async fn seed_user(pool: &PgPool, email: &str) -> db::UserRecord {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");

        db::create_user_with_mailboxes(pool, email, &password_hash, &DEFAULT_MAILBOXES)
            .await
            .expect("seed user should be created")
    }
}
