use std::sync::Arc;

use actix_web::web;
use mongodb::Database;
use rcmail_core::AppConfig;
use sqlx::PgPool;

use crate::attachments::{AttachmentObjectStore, InMemoryAttachmentObjectStore};
use crate::drafts::{DraftBodyStore, InMemoryDraftBodyStore, MongoDraftBodyStore};
use crate::queue::{InMemorySendQueue, SendQueue, InMemoryIndexQueue, IndexQueue};

#[derive(Debug, Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: Option<PgPool>,
    pub mongo: Option<Database>,
    pub draft_body_store: Arc<dyn DraftBodyStore>,
    pub attachment_object_store: Arc<dyn AttachmentObjectStore>,
    pub send_queue: Arc<dyn SendQueue>,
    pub index_queue: Arc<dyn IndexQueue>,
}

impl AppState {
    pub fn new(config: AppConfig, db: Option<PgPool>, mongo: Option<Database>) -> Self {
        let draft_body_store: Arc<dyn DraftBodyStore> = match mongo.clone() {
            Some(database) => Arc::new(MongoDraftBodyStore::new(database)),
            None => Arc::new(InMemoryDraftBodyStore::default()),
        };
        let attachment_object_store: Arc<dyn AttachmentObjectStore> =
            Arc::new(InMemoryAttachmentObjectStore::default());
        let send_queue: Arc<dyn SendQueue> = Arc::new(InMemorySendQueue::default());
        let index_queue: Arc<dyn IndexQueue> = Arc::new(InMemoryIndexQueue::default());

        Self {
            config,
            db,
            mongo,
            draft_body_store,
            attachment_object_store,
            send_queue,
            index_queue,
        }
    }

    pub fn with_attachment_object_store(
        mut self,
        attachment_object_store: Arc<dyn AttachmentObjectStore>,
    ) -> Self {
        self.attachment_object_store = attachment_object_store;
        self
    }

    pub fn with_send_queue(mut self, send_queue: Arc<dyn SendQueue>) -> Self {
        self.send_queue = send_queue;
        self
    }
}

pub fn app_config(cfg: &mut web::ServiceConfig) {
    cfg.configure(crate::routes::configure);
}
