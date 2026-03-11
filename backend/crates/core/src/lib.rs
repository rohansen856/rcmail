pub mod auth;
pub mod config;
pub mod queue;
pub mod telemetry;

pub use config::AppConfig;

pub fn api_bind() -> String {
    AppConfig::from_env().api_bind
}

pub fn worker_tick_seconds() -> u64 {
    AppConfig::from_env().worker_tick_seconds
}

pub fn mail_domain() -> String {
    AppConfig::from_env().mail_domain
}
