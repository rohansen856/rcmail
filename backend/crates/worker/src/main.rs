use std::time::Duration;

use rcmail_core::{telemetry, AppConfig};
use tracing::info;

#[tokio::main]
async fn main() {
    telemetry::init("worker");

    let config = AppConfig::from_env();
    let tick_seconds = config.worker_tick_seconds;

    info!(
        domain = %config.mail_domain,
        tick_seconds,
        environment = %config.app_env,
        "starting rcmail worker scaffold"
    );

    let mut interval = tokio::time::interval(Duration::from_secs(tick_seconds));

    loop {
        interval.tick().await;
        info!(
            domain = %config.mail_domain,
            tick_seconds,
            "worker heartbeat"
        );
    }
}
