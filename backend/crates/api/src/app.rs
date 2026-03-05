use actix_web::web;
use rcmail_core::AppConfig;
use sqlx::PgPool;

#[derive(Debug, Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: Option<PgPool>,
}

impl AppState {
    pub fn new(config: AppConfig, db: Option<PgPool>) -> Self {
        Self { config, db }
    }
}

pub fn app_config(cfg: &mut web::ServiceConfig) {
    cfg.configure(crate::routes::configure);
}
