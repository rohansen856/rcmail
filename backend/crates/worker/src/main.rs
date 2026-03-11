use rcmail_core::{telemetry, AppConfig};
use sqlx::postgres::PgPoolOptions;
use tracing::{error, info};

use worker::delivery::DeliveryContext;
use worker::smtp::SmtpSender;

#[tokio::main]
async fn main() {
    telemetry::init("worker");

    let config = AppConfig::from_env();

    info!(
        domain = %config.mail_domain,
        smtp_host = %config.smtp_host,
        smtp_port = config.smtp_port,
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

    let ctx = DeliveryContext {
        pool,
        mongo,
        smtp,
        mail_domain: config.mail_domain.clone(),
    };

    info!("worker ready, entering consumer loop");

    loop {
        match worker::consumer::poll_once(&redis, &ctx).await {
            Ok(true) => {
                // Job processed, immediately poll again
            }
            Ok(false) => {
                // BRPOP timed out, loop back
            }
            Err(e) => {
                error!(error = %e, "consumer error, sleeping before retry");
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
        }
    }
}
