//! Application state shared across handlers.

use std::sync::Arc;

use crate::config::AppConfig;
use crate::db::DbPool;
use crate::services::VideoService;
use crate::storage::{LocalStorage, SqliteVideoRepository};

/// Application state containing shared resources.
#[derive(Clone)]
pub struct AppState {
    /// Application configuration
    pub config: Arc<AppConfig>,

    /// Database connection pool
    pub db_pool: DbPool,

    /// Video service for business logic
    pub video_service: Arc<VideoService>,
}

impl AppState {
    /// Create new application state with all services initialized.
    pub async fn new(config: AppConfig, db_pool: DbPool) -> anyhow::Result<Self> {
        // Initialize storage
        let storage = Arc::new(
            LocalStorage::new(&config.storage.base_path)
                .await
                .map_err(|e| anyhow::anyhow!("Failed to initialize storage: {}", e))?,
        );

        // Initialize repository
        let repository = Arc::new(SqliteVideoRepository::new(db_pool.clone()));

        // Initialize video service
        let video_service = Arc::new(VideoService::from_config(&config, repository, storage));

        Ok(Self {
            config: Arc::new(config),
            db_pool,
            video_service,
        })
    }
}
