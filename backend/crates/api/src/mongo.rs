use mongodb::bson::doc;
use mongodb::{Client, Database};

use rcmail_core::AppConfig;

pub async fn connect(config: &AppConfig) -> Result<Database, mongodb::error::Error> {
    let client = Client::with_uri_str(&config.mongodb_url).await?;
    let database = database_handle(&client, config);
    ping(&database).await?;
    Ok(database)
}

pub async fn ping(database: &Database) -> Result<(), mongodb::error::Error> {
    database.run_command(doc! { "ping": 1 }).await.map(|_| ())
}

fn database_handle(client: &Client, config: &AppConfig) -> Database {
    client.database(&config.mongodb_database)
}

#[cfg(test)]
mod tests {
    use mongodb::Client;
    use rcmail_core::AppConfig;

    #[actix_web::test]
    async fn database_handle_uses_configured_database_name() {
        let config = AppConfig::from_env();
        let client = Client::with_uri_str(&config.mongodb_url)
            .await
            .expect("mongodb client should parse configured URI");
        let database = super::database_handle(&client, &config);

        assert_eq!(database.name(), config.mongodb_database);
    }
}
