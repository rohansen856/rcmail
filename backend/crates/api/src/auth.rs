use actix_web::http::header::AUTHORIZATION;
use actix_web::{get, post, web, HttpRequest, HttpResponse, Responder};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use rcmail_core::auth::{
    decode_access_token, decode_refresh_token, hash_password, issue_access_token,
    issue_refresh_token, verify_password,
};

use crate::app::AppState;
use crate::db::{self, MailboxRecord, UserRecord};

const DEFAULT_MAILBOXES: [&str; 5] = ["inbox", "sent", "drafts", "spam", "trash"];

#[derive(Debug, Deserialize, Serialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct LogoutRequest {
    pub refresh_token: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct MailboxResponse {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct UserResponse {
    pub id: i64,
    pub email: String,
    pub mailboxes: Vec<MailboxResponse>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub user: UserResponse,
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(register)
        .service(login)
        .service(refresh)
        .service(logout)
        .service(me);
}

#[post("/auth/register")]
async fn register(
    state: web::Data<AppState>,
    payload: web::Json<RegisterRequest>,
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

    if let Err(error) = validate_registration(&state, &payload.email, &payload.password) {
        return json_error(HttpResponse::BadRequest(), &error);
    }

    match db::find_user_by_email(pool, &payload.email).await {
        Ok(Some(_)) => return json_error(HttpResponse::Conflict(), "user already exists"),
        Ok(None) => {}
        Err(error) => return internal_error(&error.to_string()),
    }

    let password_hash = match hash_password(&payload.password) {
        Ok(hash) => hash,
        Err(error) => return internal_error(&error.to_string()),
    };

    let user = match db::create_user_with_mailboxes(
        pool,
        &payload.email,
        &password_hash,
        &DEFAULT_MAILBOXES,
    )
    .await
    {
        Ok(user) => user,
        Err(error) => return internal_error(&error.to_string()),
    };

    let response = match build_auth_response(&state, pool, &user).await {
        Ok(response) => response,
        Err(error) => return internal_error(&error),
    };

    HttpResponse::Created().json(response)
}

#[post("/auth/login")]
async fn login(state: web::Data<AppState>, payload: web::Json<LoginRequest>) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };

    let user = match db::find_user_by_email(pool, &payload.email).await {
        Ok(Some(user)) => user,
        Ok(None) => return json_error(HttpResponse::Unauthorized(), "invalid credentials"),
        Err(error) => return internal_error(&error.to_string()),
    };

    if verify_password(&payload.password, &user.password_hash).is_err() {
        return json_error(HttpResponse::Unauthorized(), "invalid credentials");
    }

    match build_auth_response(&state, pool, &user).await {
        Ok(response) => HttpResponse::Ok().json(response),
        Err(error) => internal_error(&error),
    }
}

#[post("/auth/refresh")]
async fn refresh(state: web::Data<AppState>, payload: web::Json<RefreshRequest>) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };

    let claims = match decode_refresh_token(&state.config, &payload.refresh_token) {
        Ok(claims) => claims,
        Err(_) => return json_error(HttpResponse::Unauthorized(), "invalid refresh token"),
    };

    let token_id = match claims.jti.as_deref() {
        Some(token_id) => token_id,
        None => return json_error(HttpResponse::Unauthorized(), "invalid refresh token"),
    };

    let user_id = match db::find_active_refresh_session_user_id(pool, token_id).await {
        Ok(Some(user_id)) => user_id,
        Ok(None) => return json_error(HttpResponse::Unauthorized(), "refresh session not found"),
        Err(error) => return internal_error(&error.to_string()),
    };

    let user = match db::find_user_by_id(pool, user_id).await {
        Ok(Some(user)) => user,
        Ok(None) => return json_error(HttpResponse::Unauthorized(), "user not found"),
        Err(error) => return internal_error(&error.to_string()),
    };

    let new_token_id = Uuid::new_v4().to_string();
    if let Err(error) = db::rotate_refresh_session(pool, token_id, &new_token_id, user.id).await {
        return internal_error(&error.to_string());
    }

    match build_auth_response_without_insert(&state, pool, &user, new_token_id).await {
        Ok(response) => HttpResponse::Ok().json(response),
        Err(error) => internal_error(&error),
    }
}

#[post("/auth/logout")]
async fn logout(state: web::Data<AppState>, payload: web::Json<LogoutRequest>) -> impl Responder {
    let pool = match state.db.as_ref() {
        Some(pool) => pool,
        None => {
            return json_error(
                HttpResponse::ServiceUnavailable(),
                "database not configured",
            )
        }
    };

    let claims = match decode_refresh_token(&state.config, &payload.refresh_token) {
        Ok(claims) => claims,
        Err(_) => return json_error(HttpResponse::Unauthorized(), "invalid refresh token"),
    };

    let token_id = match claims.jti.as_deref() {
        Some(token_id) => token_id,
        None => return json_error(HttpResponse::Unauthorized(), "invalid refresh token"),
    };

    match db::revoke_refresh_session(pool, token_id).await {
        Ok(_) => HttpResponse::NoContent().finish(),
        Err(error) => internal_error(&error.to_string()),
    }
}

#[get("/auth/me")]
async fn me(state: web::Data<AppState>, request: HttpRequest) -> impl Responder {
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

    let user = match db::find_user_by_id(pool, user_id).await {
        Ok(Some(user)) => user,
        Ok(None) => return json_error(HttpResponse::Unauthorized(), "user not found"),
        Err(error) => return internal_error(&error.to_string()),
    };

    match db::list_mailboxes(pool, user.id).await {
        Ok(mailboxes) => HttpResponse::Ok().json(UserResponse {
            id: user.id,
            email: user.email,
            mailboxes: map_mailboxes(mailboxes),
        }),
        Err(error) => internal_error(&error.to_string()),
    }
}

async fn build_auth_response(
    state: &AppState,
    pool: &sqlx::PgPool,
    user: &UserRecord,
) -> Result<AuthResponse, String> {
    build_auth_response_with_token_id(state, pool, user, Uuid::new_v4().to_string()).await
}

async fn build_auth_response_with_token_id(
    state: &AppState,
    pool: &sqlx::PgPool,
    user: &UserRecord,
    token_id: String,
) -> Result<AuthResponse, String> {
    db::insert_refresh_session(pool, user.id, &token_id)
        .await
        .map_err(|error| error.to_string())?;

    build_auth_response_without_insert(state, pool, user, token_id).await
}

async fn build_auth_response_without_insert(
    state: &AppState,
    pool: &sqlx::PgPool,
    user: &UserRecord,
    token_id: String,
) -> Result<AuthResponse, String> {
    let access_token = issue_access_token(&state.config, user.id.to_string(), user.email.clone())
        .map_err(|error| error.to_string())?;
    let refresh_token = issue_refresh_token(
        &state.config,
        user.id.to_string(),
        user.email.clone(),
        token_id.clone(),
    )
    .map_err(|error| error.to_string())?;
    let mailboxes = db::list_mailboxes(pool, user.id)
        .await
        .map_err(|error| error.to_string())?;

    Ok(AuthResponse {
        access_token,
        refresh_token,
        user: UserResponse {
            id: user.id,
            email: user.email.clone(),
            mailboxes: map_mailboxes(mailboxes),
        },
    })
}

fn map_mailboxes(mailboxes: Vec<MailboxRecord>) -> Vec<MailboxResponse> {
    mailboxes
        .into_iter()
        .map(|mailbox| MailboxResponse {
            id: mailbox.id,
            name: mailbox.name,
        })
        .collect()
}

fn validate_registration(state: &AppState, email: &str, password: &str) -> Result<(), String> {
    let expected_suffix = format!("@{}", state.config.mail_domain);
    if !email.ends_with(&expected_suffix) {
        return Err(format!(
            "email must belong to the {} domain",
            state.config.mail_domain
        ));
    }

    if password.len() < 8 {
        return Err("password must be at least 8 characters".to_string());
    }

    Ok(())
}

pub(crate) fn access_user_id(state: &AppState, request: &HttpRequest) -> Result<i64, HttpResponse> {
    let token = bearer_token(request)
        .ok_or_else(|| json_error(HttpResponse::Unauthorized(), "missing bearer token"))?;
    let claims = decode_access_token(&state.config, token)
        .map_err(|_| json_error(HttpResponse::Unauthorized(), "invalid access token"))?;

    claims
        .sub
        .parse::<i64>()
        .map_err(|_| json_error(HttpResponse::Unauthorized(), "invalid access token"))
}

pub(crate) fn bearer_token(request: &HttpRequest) -> Option<&str> {
    request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|header| header.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
}

pub(crate) fn json_error(
    mut response: actix_web::HttpResponseBuilder,
    message: &str,
) -> HttpResponse {
    response.json(serde_json::json!({ "error": message }))
}

pub(crate) fn internal_error(message: &str) -> HttpResponse {
    json_error(HttpResponse::InternalServerError(), message)
}

#[cfg(test)]
mod tests {
    use actix_web::{http::StatusCode, test, web, App};
    use sqlx::PgPool;

    use rcmail_core::AppConfig;

    use crate::app::{app_config, AppState};
    use crate::auth::{
        LoginRequest, LogoutRequest, RefreshRequest, RegisterRequest, DEFAULT_MAILBOXES,
    };
    use crate::db;

    #[sqlx::test(migrations = "../../migrations")]
    async fn register_creates_default_mailboxes(pool: PgPool) {
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    AppConfig::from_env(),
                    Some(pool.clone()),
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let request = test::TestRequest::post()
            .uri("/auth/register")
            .set_json(RegisterRequest {
                email: "alice@rcmail.local".to_string(),
                password: "supersecret".to_string(),
            })
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::CREATED);
        let body: serde_json::Value = test::read_body_json(response).await;
        let mailboxes = body["user"]["mailboxes"]
            .as_array()
            .expect("mailboxes should be returned");

        assert_eq!(mailboxes.len(), DEFAULT_MAILBOXES.len());

        let stored_mailboxes = db::list_mailboxes(
            &pool,
            body["user"]["id"]
                .as_i64()
                .expect("user id should be returned"),
        )
        .await
        .expect("mailboxes should be queryable");

        assert_eq!(stored_mailboxes.len(), DEFAULT_MAILBOXES.len());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn login_returns_tokens_for_existing_user(pool: PgPool) {
        let password_hash =
            rcmail_core::auth::hash_password("supersecret").expect("password should hash");
        let user = db::create_user_with_mailboxes(
            &pool,
            "alice@rcmail.local",
            &password_hash,
            &DEFAULT_MAILBOXES,
        )
        .await
        .expect("user should be created");

        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    AppConfig::from_env(),
                    Some(pool.clone()),
                    None,
                )))
                .configure(app_config),
        )
        .await;
        let request = test::TestRequest::post()
            .uri("/auth/login")
            .set_json(LoginRequest {
                email: user.email.clone(),
                password: "supersecret".to_string(),
            })
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::OK);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert!(body["access_token"].as_str().is_some());
        assert!(body["refresh_token"].as_str().is_some());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn refresh_rotates_refresh_session(pool: PgPool) {
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    AppConfig::from_env(),
                    Some(pool.clone()),
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let register_request = test::TestRequest::post()
            .uri("/auth/register")
            .set_json(RegisterRequest {
                email: "alice@rcmail.local".to_string(),
                password: "supersecret".to_string(),
            })
            .to_request();
        let register_response = test::call_service(&app, register_request).await;
        let register_body: serde_json::Value = test::read_body_json(register_response).await;
        let refresh_token = register_body["refresh_token"]
            .as_str()
            .expect("refresh token should be returned")
            .to_string();

        let request = test::TestRequest::post()
            .uri("/auth/refresh")
            .set_json(RefreshRequest {
                refresh_token: refresh_token.clone(),
            })
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::OK);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert_ne!(
            body["refresh_token"]
                .as_str()
                .expect("new refresh token should exist"),
            refresh_token
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn me_returns_user_and_mailboxes(pool: PgPool) {
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    AppConfig::from_env(),
                    Some(pool.clone()),
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let register_request = test::TestRequest::post()
            .uri("/auth/register")
            .set_json(RegisterRequest {
                email: "alice@rcmail.local".to_string(),
                password: "supersecret".to_string(),
            })
            .to_request();
        let register_response = test::call_service(&app, register_request).await;
        let register_body: serde_json::Value = test::read_body_json(register_response).await;
        let access_token = register_body["access_token"]
            .as_str()
            .expect("access token should be returned")
            .to_string();

        let request = test::TestRequest::get()
            .uri("/auth/me")
            .insert_header(("Authorization", format!("Bearer {access_token}")))
            .to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::OK);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert_eq!(body["email"], "alice@rcmail.local");
        assert_eq!(
            body["mailboxes"]
                .as_array()
                .expect("mailboxes should be returned")
                .len(),
            DEFAULT_MAILBOXES.len()
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn logout_revokes_refresh_session(pool: PgPool) {
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    AppConfig::from_env(),
                    Some(pool.clone()),
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let register_request = test::TestRequest::post()
            .uri("/auth/register")
            .set_json(RegisterRequest {
                email: "alice@rcmail.local".to_string(),
                password: "supersecret".to_string(),
            })
            .to_request();
        let register_response = test::call_service(&app, register_request).await;
        let register_body: serde_json::Value = test::read_body_json(register_response).await;
        let refresh_token = register_body["refresh_token"]
            .as_str()
            .expect("refresh token should be returned")
            .to_string();

        let logout_request = test::TestRequest::post()
            .uri("/auth/logout")
            .set_json(LogoutRequest {
                refresh_token: refresh_token.clone(),
            })
            .to_request();
        let logout_response = test::call_service(&app, logout_request).await;

        assert_eq!(logout_response.status(), StatusCode::NO_CONTENT);

        let refresh_request = test::TestRequest::post()
            .uri("/auth/refresh")
            .set_json(RefreshRequest { refresh_token })
            .to_request();
        let refresh_response = test::call_service(&app, refresh_request).await;

        assert_eq!(refresh_response.status(), StatusCode::UNAUTHORIZED);
    }
}
