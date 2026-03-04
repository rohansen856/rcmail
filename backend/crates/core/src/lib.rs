use std::env;

pub fn env_or(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

pub fn api_bind() -> String {
    env_or("API_BIND", "0.0.0.0:8080")
}

pub fn worker_tick_seconds() -> u64 {
    env::var("WORKER_TICK_SECONDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(30)
}

pub fn mail_domain() -> String {
    env_or("MAIL_DOMAIN", "rcmail.local")
}

