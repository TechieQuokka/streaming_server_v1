//! Database module for SQLite operations.

use sqlx::{sqlite::SqlitePoolOptions, Pool, Sqlite};
use std::time::Duration;

use crate::error::RepositoryError;

/// Type alias for SQLite connection pool.
pub type DbPool = Pool<Sqlite>;

/// Database configuration for connection pool.
#[derive(Debug, Clone)]
pub struct DbConfig {
    /// Database URL (e.g., "sqlite:./data/db.sqlite?mode=rwc")
    pub url: String,

    /// Maximum number of connections in the pool
    pub max_connections: u32,

    /// Connection timeout in seconds
    pub connect_timeout_secs: u64,
}

impl Default for DbConfig {
    fn default() -> Self {
        Self {
            url: "sqlite:./data/db.sqlite?mode=rwc".to_string(),
            max_connections: 5,
            connect_timeout_secs: 30,
        }
    }
}

/// Create a new database connection pool.
pub async fn create_pool(config: &DbConfig) -> Result<DbPool, RepositoryError> {
    let pool = SqlitePoolOptions::new()
        .max_connections(config.max_connections)
        .acquire_timeout(Duration::from_secs(config.connect_timeout_secs))
        .connect(&config.url)
        .await
        .map_err(RepositoryError::Database)?;

    Ok(pool)
}

/// Run database migrations.
pub async fn run_migrations(pool: &DbPool) -> Result<(), RepositoryError> {
    // Read and execute the migration file
    let migration_sql = include_str!("../../migrations/001_initial.sql");

    sqlx::raw_sql(migration_sql)
        .execute(pool)
        .await
        .map_err(RepositoryError::Database)?;

    tracing::info!("Database migrations completed successfully");
    Ok(())
}

/// Initialize database: create pool and run migrations.
pub async fn init(url: &str) -> Result<DbPool, RepositoryError> {
    let config = DbConfig {
        url: url.to_string(),
        ..Default::default()
    };

    let pool = create_pool(&config).await?;
    run_migrations(&pool).await?;

    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_create_in_memory_pool() {
        let config = DbConfig {
            url: "sqlite::memory:".to_string(),
            max_connections: 1,
            connect_timeout_secs: 5,
        };

        let pool = create_pool(&config).await;
        assert!(pool.is_ok());
    }
}
