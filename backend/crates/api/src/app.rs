use std::sync::Arc;

use actix_web::web;
use mongodb::Database;
use rcmail_core::AppConfig;
use sqlx::PgPool;

use crate::drafts::{DraftBodyStore, InMemoryDraftBodyStore, MongoDraftBodyStore};

#[derive(Debug, Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: Option<PgPool>,
    pub mongo: Option<Database>,
    pub draft_body_store: Arc<dyn DraftBodyStore>,
}

impl AppState {
    pub fn new(config: AppConfig, db: Option<PgPool>, mongo: Option<Database>) -> Self {
        let draft_body_store: Arc<dyn DraftBodyStore> = match mongo.clone() {
            Some(database) => Arc::new(MongoDraftBodyStore::new(database)),
            None => Arc::new(InMemoryDraftBodyStore::default()),
        };

        Self {
            config,
            db,
            mongo,
            draft_body_store,
        }
    }
}

pub fn app_config(cfg: &mut web::ServiceConfig) {
    cfg.configure(crate::routes::configure);
}
