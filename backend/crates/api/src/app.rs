use std::sync::Arc;

use actix_web::web;
use mongodb::Database;
use rcmail_core::AppConfig;
use sqlx::PgPool;

use crate::attachments::{AttachmentObjectStore, InMemoryAttachmentObjectStore};
use crate::drafts::{DraftBodyStore, InMemoryDraftBodyStore, MongoDraftBodyStore};

#[derive(Debug, Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: Option<PgPool>,
    pub mongo: Option<Database>,
    pub draft_body_store: Arc<dyn DraftBodyStore>,
    pub attachment_object_store: Arc<dyn AttachmentObjectStore>,
}

impl AppState {
    pub fn new(config: AppConfig, db: Option<PgPool>, mongo: Option<Database>) -> Self {
        let draft_body_store: Arc<dyn DraftBodyStore> = match mongo.clone() {
            Some(database) => Arc::new(MongoDraftBodyStore::new(database)),
            None => Arc::new(InMemoryDraftBodyStore::default()),
        };
        let attachment_object_store: Arc<dyn AttachmentObjectStore> =
            Arc::new(InMemoryAttachmentObjectStore::default());

        Self {
            config,
            db,
            mongo,
            draft_body_store,
            attachment_object_store,
        }
    }

    pub fn with_attachment_object_store(
        mut self,
        attachment_object_store: Arc<dyn AttachmentObjectStore>,
    ) -> Self {
        self.attachment_object_store = attachment_object_store;
        self
    }
}

pub fn app_config(cfg: &mut web::ServiceConfig) {
    cfg.configure(crate::routes::configure);
}
