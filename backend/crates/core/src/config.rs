use std::env;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub app_env: String,
    pub api_bind: String,
    pub worker_tick_seconds: u64,
    pub mail_domain: String,
    pub jwt_access_secret: String,
    pub jwt_refresh_secret: String,
    pub postgres_url: String,
    pub mongodb_url: String,
    pub mongodb_database: String,
    pub redis_url: String,
    pub minio_endpoint: String,
    pub minio_access_key: String,
    pub minio_secret_key: String,
    pub minio_region: String,
    pub minio_attachments_bucket: String,
    pub elasticsearch_url: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub spamc_host: String,
    pub spamc_port: u16,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let postgres_host = env_or("POSTGRES_HOST", "postgres");
        let postgres_port = env_or("POSTGRES_PORT", "5432");
        let postgres_db = env_or("POSTGRES_DB", "rcmail");
        let postgres_user = env_or("POSTGRES_USER", "rcmail");
        let postgres_password = env_or("POSTGRES_PASSWORD", "rcmail");

        let mongo_host = env_or("MONGO_HOST", "mongodb");
        let mongo_port = env_or("MONGO_PORT", "27017");
        let mongo_db = env_or("MONGO_INITDB_DATABASE", "rcmail");

        let redis_host = env_or("REDIS_HOST", "redis");
        let redis_port = env_or("REDIS_PORT", "6379");

        let minio_host = env_or("MINIO_HOST", "minio");
        let minio_port = env_or("MINIO_PORT", "9000");
        let minio_root_user = env_or("MINIO_ROOT_USER", "minioadmin");
        let minio_root_password = env_or("MINIO_ROOT_PASSWORD", "minioadmin");

        let elasticsearch_host = env_or("ELASTICSEARCH_HOST", "elasticsearch");
        let elasticsearch_port = env_or("ELASTICSEARCH_PORT", "9200");

        Self {
            app_env: env_or("APP_ENV", "development"),
            api_bind: env_or("API_BIND", "0.0.0.0:8080"),
            worker_tick_seconds: env_u64_or("WORKER_TICK_SECONDS", 30),
            mail_domain: env_or("MAIL_DOMAIN", "rcmail.local"),
            jwt_access_secret: env_or("JWT_ACCESS_SECRET", "change-me-access-secret"),
            jwt_refresh_secret: env_or("JWT_REFRESH_SECRET", "change-me-refresh-secret"),
            postgres_url: env_or(
                "POSTGRES_URL",
                &format!(
                    "postgres://{postgres_user}:{postgres_password}@{postgres_host}:{postgres_port}/{postgres_db}"
                ),
            ),
            mongodb_url: env_or(
                "MONGODB_URL",
                &format!("mongodb://{mongo_host}:{mongo_port}/{mongo_db}"),
            ),
            mongodb_database: mongo_db.clone(),
            redis_url: env_or("REDIS_URL", &format!("redis://{redis_host}:{redis_port}")),
            minio_endpoint: env_or("MINIO_ENDPOINT", &format!("http://{minio_host}:{minio_port}")),
            minio_access_key: env_or("MINIO_ACCESS_KEY", &minio_root_user),
            minio_secret_key: env_or("MINIO_SECRET_KEY", &minio_root_password),
            minio_region: env_or("MINIO_REGION", "us-east-1"),
            minio_attachments_bucket: env_or("MINIO_ATTACHMENTS_BUCKET", "attachments"),
            elasticsearch_url: env_or(
                "ELASTICSEARCH_URL",
                &format!("http://{elasticsearch_host}:{elasticsearch_port}"),
            ),
            smtp_host: env_or("SMTP_HOST", "postfix"),
            smtp_port: env_u16_or("SMTP_PORT", 25),
            spamc_host: env_or("SPAMC_HOST", "spamassassin"),
            spamc_port: env_u16_or("SPAMC_PORT", 783),
        }
    }
}

fn env_or(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

fn env_u64_or(key: &str, default: u64) -> u64 {
    env::var(key)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(default)
}

fn env_u16_or(key: &str, default: u16) -> u16 {
    env::var(key)
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::AppConfig;

    #[test]
    fn config_uses_defaults() {
        let config = AppConfig::from_env();

        assert_eq!(config.app_env, "development");
        assert_eq!(config.api_bind, "0.0.0.0:8080");
        assert_eq!(config.worker_tick_seconds, 30);
        assert_eq!(config.jwt_access_secret, "change-me-access-secret");
        assert_eq!(config.jwt_refresh_secret, "change-me-refresh-secret");
        assert!(config.postgres_url.contains("postgres://"));
        assert!(config.mongodb_url.contains("mongodb://"));
        assert_eq!(config.mongodb_database, "rcmail");
        assert!(config.redis_url.starts_with("redis://"));
        assert_eq!(config.minio_access_key, "minioadmin");
        assert_eq!(config.minio_secret_key, "minioadmin");
        assert_eq!(config.minio_region, "us-east-1");
        assert_eq!(config.minio_attachments_bucket, "attachments");
    }
}
