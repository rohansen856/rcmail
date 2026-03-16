use actix_web::{get, web, HttpResponse, Responder};
use serde::Serialize;

use crate::app::AppState;

#[derive(Debug, Serialize, PartialEq, Eq)]
struct StatusResponse<'a> {
    status: &'a str,
    service: &'a str,
    environment: &'a str,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct RootResponse<'a> {
    service: &'a str,
    domain: &'a str,
    environment: &'a str,
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(root)
        .service(health)
        .service(ready)
        .configure(crate::attachment_routes::configure)
        .configure(crate::draft_routes::configure)
        .configure(crate::send_routes::configure)
        .configure(crate::email_routes::configure)
        .configure(crate::mailbox_routes::configure)
        .configure(crate::label_routes::configure)
        .configure(crate::search_routes::configure)
        .configure(crate::auth::configure);
}

#[get("/")]
async fn root(state: web::Data<AppState>) -> impl Responder {
    HttpResponse::Ok().json(RootResponse {
        service: "rcmail-api",
        domain: &state.config.mail_domain,
        environment: &state.config.app_env,
    })
}

#[get("/health")]
async fn health(state: web::Data<AppState>) -> impl Responder {
    HttpResponse::Ok().json(StatusResponse {
        status: "ok",
        service: "rcmail-api",
        environment: &state.config.app_env,
    })
}

#[get("/ready")]
async fn ready(state: web::Data<AppState>) -> impl Responder {
    let postgres_ready = if let Some(pool) = &state.db {
        sqlx::query_scalar::<_, i64>("SELECT 1")
            .fetch_one(pool)
            .await
            .is_ok()
    } else {
        false
    };

    let mongo_ready = if let Some(database) = &state.mongo {
        crate::mongo::ping(database).await.is_ok()
    } else {
        false
    };

    if !postgres_ready || !mongo_ready {
        return HttpResponse::ServiceUnavailable().json(StatusResponse {
            status: "not-ready",
            service: "rcmail-api",
            environment: &state.config.app_env,
        });
    }

    HttpResponse::Ok().json(StatusResponse {
        status: "ready",
        service: "rcmail-api",
        environment: &state.config.app_env,
    })
}

#[cfg(test)]
mod tests {
    use actix_web::{http::StatusCode, test, web, App};
    use rcmail_core::AppConfig;

    use crate::app::{app_config, AppState};

    #[actix_web::test]
    async fn health_route_returns_ok() {
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    AppConfig::from_env(),
                    None,
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let request = test::TestRequest::get().uri("/health").to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::OK);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert_eq!(body["status"], "ok");
        assert_eq!(body["service"], "rcmail-api");
    }

    #[actix_web::test]
    async fn root_route_returns_domain() {
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    AppConfig::from_env(),
                    None,
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let request = test::TestRequest::get().uri("/").to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::OK);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert_eq!(body["domain"], "rcmail.local");
    }

    #[actix_web::test]
    async fn ready_route_requires_database_connection() {
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(AppState::new(
                    AppConfig::from_env(),
                    None,
                    None,
                )))
                .configure(app_config),
        )
        .await;

        let request = test::TestRequest::get().uri("/ready").to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body: serde_json::Value = test::read_body_json(response).await;
        assert_eq!(body["status"], "not-ready");
    }
}
