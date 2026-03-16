use rcmail_core::{telemetry, AppConfig};
use sqlx::postgres::PgPoolOptions;
use tracing::{error, info};

use worker::delivery::DeliveryContext;
use worker::indexer::IndexerContext;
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
        es_url = %config.elasticsearch_url,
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
        redis_client: redis.clone(),
        attachment_store: api::attachments::InMemoryAttachmentObjectStore::default(),
        mail_domain: config.mail_domain.clone(),
        spamc_host: config.spamc_host.clone(),
        spamc_port: config.spamc_port,
    };

    let index_ctx = IndexerContext {
        pool: pool.clone(),
        mongo: mongo.clone(),
        es_url: config.elasticsearch_url.clone(),
    };

    // Ensure ES index exists (idempotent, best-effort)
    worker::indexer::ensure_index(&config.elasticsearch_url).await;

    info!("worker ready, entering triple consumer loop");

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
            result = worker::indexer::poll_once(&redis, &index_ctx) => {
                match result {
                    Ok(true) => {}
                    Ok(false) => {}
                    Err(e) => {
                        error!(queue = "index", error = %e, "consumer error");
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    }
                }
            }
        }
    }
}

