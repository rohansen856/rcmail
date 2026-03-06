use actix_web::web;
use mongodb::Database;
use rcmail_core::AppConfig;
use sqlx::PgPool;

#[derive(Debug, Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: Option<PgPool>,
    pub mongo: Option<Database>,
}

impl AppState {
    pub fn new(config: AppConfig, db: Option<PgPool>, mongo: Option<Database>) -> Self {
        Self { config, db, mongo }
    }
}

pub fn app_config(cfg: &mut web::ServiceConfig) {
    cfg.configure(crate::routes::configure);
}
