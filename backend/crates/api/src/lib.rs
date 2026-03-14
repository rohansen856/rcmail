pub mod app;
pub mod attachment_routes;
pub mod attachments;
pub mod auth;
pub mod db;
pub mod draft_routes;
pub mod drafts;
pub mod email_routes;
pub mod emails;
pub mod label_routes;
pub mod mailbox_routes;
pub mod minio;
pub mod mongo;
pub mod queue;
pub mod routes;
pub mod send_routes;

pub use app::{app_config, AppState};
