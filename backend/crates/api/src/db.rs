use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use rcmail_core::AppConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRecord {
    pub id: i64,
    pub email: String,
    pub password_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailboxRecord {
    pub id: i64,
    pub name: String,
}

pub async fn connect(config: &AppConfig) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.postgres_url)
        .await
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("../../migrations").run(pool).await
}

pub async fn create_user_with_mailboxes(
    pool: &PgPool,
    email: &str,
    password_hash: &str,
    mailbox_names: &[&str],
) -> Result<UserRecord, sqlx::Error> {
    let mut tx = pool.begin().await?;

    let (user_id, user_email, user_password_hash): (i64, String, String) = sqlx::query_as(
        "INSERT INTO users (email, password_hash) VALUES ($1, $2) RETURNING id, email, password_hash",
    )
    .bind(email)
    .bind(password_hash)
    .fetch_one(&mut *tx)
    .await?;

    for mailbox_name in mailbox_names {
        sqlx::query("INSERT INTO mailboxes (user_id, name) VALUES ($1, $2)")
            .bind(user_id)
            .bind(mailbox_name)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    Ok(UserRecord {
        id: user_id,
        email: user_email,
        password_hash: user_password_hash,
    })
}

pub async fn find_user_by_email(
    pool: &PgPool,
    email: &str,
) -> Result<Option<UserRecord>, sqlx::Error> {
    sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, email, password_hash FROM users WHERE email = $1",
    )
    .bind(email)
    .fetch_optional(pool)
    .await
    .map(|record| {
        record.map(|(id, email, password_hash)| UserRecord {
            id,
            email,
            password_hash,
        })
    })
}

pub async fn find_user_by_id(
    pool: &PgPool,
    user_id: i64,
) -> Result<Option<UserRecord>, sqlx::Error> {
    sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, email, password_hash FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map(|record| {
        record.map(|(id, email, password_hash)| UserRecord {
            id,
            email,
            password_hash,
        })
    })
}

pub async fn list_mailboxes(
    pool: &PgPool,
    user_id: i64,
) -> Result<Vec<MailboxRecord>, sqlx::Error> {
    sqlx::query_as::<_, (i64, String)>(
        "SELECT id, name FROM mailboxes WHERE user_id = $1 ORDER BY id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map(|records| {
        records
            .into_iter()
            .map(|(id, name)| MailboxRecord { id, name })
            .collect()
    })
}

pub async fn insert_refresh_session(
    pool: &PgPool,
    user_id: i64,
    token_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO refresh_sessions (user_id, token_id, expires_at) VALUES ($1, $2, NOW() + INTERVAL '30 days')",
    )
    .bind(user_id)
    .bind(token_id)
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn find_active_refresh_session_user_id(
    pool: &PgPool,
    token_id: &str,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar::<_, i64>(
        "SELECT user_id FROM refresh_sessions WHERE token_id = $1 AND revoked_at IS NULL AND expires_at > NOW()",
    )
    .bind(token_id)
    .fetch_optional(pool)
    .await
}

pub async fn revoke_refresh_session(pool: &PgPool, token_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE refresh_sessions SET revoked_at = NOW() WHERE token_id = $1 AND revoked_at IS NULL",
    )
    .bind(token_id)
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn rotate_refresh_session(
    pool: &PgPool,
    old_token_id: &str,
    new_token_id: &str,
    user_id: i64,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;

    sqlx::query(
        "UPDATE refresh_sessions SET revoked_at = NOW() WHERE token_id = $1 AND revoked_at IS NULL",
    )
    .bind(old_token_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO refresh_sessions (user_id, token_id, expires_at) VALUES ($1, $2, NOW() + INTERVAL '30 days')",
    )
    .bind(user_id)
    .bind(new_token_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(())
}
