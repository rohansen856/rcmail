use std::sync::Arc;

use actix_web::{web, App, HttpServer};
use api::{app_config, AppState};
use rcmail_core::{telemetry, AppConfig};
use tracing::info;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    telemetry::init("api");

    let config = AppConfig::from_env();
    let bind = config.api_bind.clone();
    let db = api::db::connect(&config)
        .await
        .map_err(|error| std::io::Error::other(format!("postgres connect failed: {error}")))?;
    api::db::migrate(&db)
        .await
        .map_err(|error| std::io::Error::other(format!("migration failed: {error}")))?;
    let mongo = api::mongo::connect(&config)
        .await
        .map_err(|error| std::io::Error::other(format!("mongodb connect failed: {error}")))?;
    let minio_store = api::minio::MinioAttachmentObjectStore::connect(&config)
        .await
        .map_err(|error| std::io::Error::other(format!("minio connect failed: {error}")))?;
    let redis_queue = api::queue::RedisSendQueue::connect(&config.redis_url)
        .await
        .map_err(|error| std::io::Error::other(format!("redis connect failed: {error}")))?;
    let state = AppState::new(config.clone(), Some(db), Some(mongo))
        .with_attachment_object_store(Arc::new(minio_store))
        .with_send_queue(Arc::new(redis_queue));

    info!(
        bind = %bind,
        domain = %config.mail_domain,
        environment = %config.app_env,
        "starting rcmail api"
    );

    HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(state.clone()))
            .configure(app_config)
    })
    .bind(bind)?
    .run()
    .await
}
