pub mod albums;
pub mod folders;
pub mod migrations;
pub mod models;
pub mod videos;

use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};
use std::str::FromStr;
use std::time::Duration;

pub async fn init_pool(db_path: &str) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path))?
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_millis(5000))
        .foreign_keys(true);

    // Run migrations on a short-lived pool and close it before serving queries:
    // ALTER TABLE statements on the same connection would leave prepared
    // `SELECT *` metadata stale (sqlx statement cache) and panic on row reads.
    let migration_pool = SqlitePool::connect_with(options.clone()).await?;
    migrations::run(&migration_pool).await?;
    migration_pool.close().await;

    SqlitePool::connect_with(options).await
}
