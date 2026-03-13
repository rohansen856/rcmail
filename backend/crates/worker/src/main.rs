use rcmail_core::{telemetry, AppConfig};
use sqlx::postgres::PgPoolOptions;
use tracing::{error, info};

use worker::delivery::DeliveryContext;
use worker::ingest::IngestContext;
use worker::smtp::SmtpSender;

#[tokio::main]
async fn main() {
    telemetry::init("worker");

    let config = AppConfig::from_env();

    info!(
        domain = %config.mail_domain,
        smtp_host = %config.smtp_host,
        smtp_port = config.smtp_port,
        spamc_host = %config.spamc_host,
        spamc_port = config.spamc_port,
        environment = %config.app_env,
        "starting rcmail worker"
    );

    // Connect to Postgres
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.postgres_url)
        .await
        .expect("failed to connect to Postgres");

    // Run migrations
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migration failed");

    // Connect to MongoDB
    let mongo_client = mongodb::Client::with_uri_str(&config.mongodb_url)
        .await
        .expect("failed to connect to MongoDB");
    let mongo = mongo_client.database(&config.mongodb_database);

    // Connect to Redis
    let redis = redis::Client::open(config.redis_url.as_str())
        .expect("failed to create Redis client");

    // Create SMTP sender
    let smtp = SmtpSender::new(&config.smtp_host, config.smtp_port);

    let send_ctx = DeliveryContext {
        pool: pool.clone(),
        mongo: mongo.clone(),
        smtp,
        mail_domain: config.mail_domain.clone(),
    };

    let ingest_ctx = IngestContext {
        pool: pool.clone(),
        mongo: mongo.clone(),
        attachment_store: api::attachments::InMemoryAttachmentObjectStore::default(),
        mail_domain: config.mail_domain.clone(),
        spamc_host: config.spamc_host.clone(),
        spamc_port: config.spamc_port,
    };

    info!("worker ready, entering dual consumer loop");

    loop {
        tokio::select! {
            result = worker::consumer::poll_once(&redis, &send_ctx) => {
                match result {
                    Ok(true) => {}
                    Ok(false) => {}
                    Err(e) => {
                        error!(queue = "send", error = %e, "consumer error");
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    }
                }
            }
            result = worker::ingest::poll_once(&redis, &ingest_ctx) => {
                match result {
                    Ok(true) => {}
                    Ok(false) => {}
                    Err(e) => {
                        error!(queue = "ingest", error = %e, "consumer error");
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    }
                }
            }
        }
    }
}
