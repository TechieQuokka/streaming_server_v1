//! Common test utilities and fixtures.

use sqlx::SqlitePool;
use std::path::PathBuf;
use tempfile::TempDir;

use streaming_server_v1::{
    config::{
        AppConfig, CorsConfig, DatabaseConfig, FfmpegConfig, LoggingConfig, RateLimitConfig,
        ServerConfig, StorageConfig, UploadConfig,
    },
    AppState,
};

/// Test fixture that manages temporary directories and database.
pub struct TestFixture {
    pub temp_dir: TempDir,
    pub config: AppConfig,
    pub db_pool: SqlitePool,
}

impl TestFixture {
    /// Create a new test fixture with a temporary database and storage.
    pub async fn new() -> Self {
        let temp_dir = TempDir::new().expect("Failed to create temp directory");
        let temp_path = temp_dir.path();

        // Create subdirectories
        std::fs::create_dir_all(temp_path.join("videos")).unwrap();
        std::fs::create_dir_all(temp_path.join("thumbnails")).unwrap();
        std::fs::create_dir_all(temp_path.join("temp")).unwrap();

        // Create test configuration
        let config = AppConfig {
            server: ServerConfig {
                host: "127.0.0.1".to_string(),
                port: 0, // Random port
            },
            storage: StorageConfig {
                storage_type: "local".to_string(),
                base_path: temp_path.to_path_buf(),
                videos_dir: "videos".to_string(),
                thumbnails_dir: "thumbnails".to_string(),
            },
            database: DatabaseConfig {
                url: format!("sqlite:{}?mode=rwc", temp_path.join("test.db").display()),
            },
            upload: UploadConfig {
                max_file_size: 10 * 1024 * 1024, // 10MB for tests
                allowed_extensions: vec![
                    "mp4".to_string(),
                    "mkv".to_string(),
                    "webm".to_string(),
                ],
                temp_dir: temp_path.join("temp"),
            },
            ffmpeg: FfmpegConfig {
                ffprobe_path: "ffprobe".to_string(),
                ffmpeg_path: "ffmpeg".to_string(),
                thumbnail_time: "00:00:01".to_string(),
                thumbnail_width: 160,
            },
            logging: LoggingConfig {
                level: "warn".to_string(),
                format: "pretty".to_string(),
            },
            rate_limit: RateLimitConfig {
                enabled: false, // Disable rate limiting for tests
                requests_per_second: 1000,
                burst_size: 1000,
                cleanup_interval_secs: 300,
                trust_proxy_headers: false,
            },
            cors: CorsConfig {
                allowed_origins: vec!["*".to_string()], // Allow all origins in tests
                allow_credentials: false,
                max_age_secs: 3600,
            },
        };

        // Initialize database
        let db_pool = streaming_server_v1::db::init(&config.database.url)
            .await
            .expect("Failed to initialize test database");

        Self {
            temp_dir,
            config,
            db_pool,
        }
    }

    /// Create application state for testing.
    pub async fn app_state(&self) -> AppState {
        AppState::new(self.config.clone(), self.db_pool.clone())
            .await
            .expect("Failed to create app state")
    }

    /// Get path to the videos directory.
    pub fn videos_path(&self) -> PathBuf {
        self.temp_dir.path().join("videos")
    }

    /// Get path to the thumbnails directory.
    pub fn thumbnails_path(&self) -> PathBuf {
        self.temp_dir.path().join("thumbnails")
    }

    /// Create a minimal valid MP4 file for testing.
    /// Note: This creates a minimal ftyp box that looks like an MP4 header.
    pub fn create_test_video(&self) -> Vec<u8> {
        // Minimal MP4 file structure (just ftyp box)
        // This is enough to pass file type detection but won't play
        let mut data = Vec::new();

        // ftyp box
        let ftyp_size: u32 = 20;
        data.extend_from_slice(&ftyp_size.to_be_bytes()); // Box size
        data.extend_from_slice(b"ftyp"); // Box type
        data.extend_from_slice(b"isom"); // Major brand
        data.extend_from_slice(&0u32.to_be_bytes()); // Minor version
        data.extend_from_slice(b"isom"); // Compatible brands

        // Add some padding to make it look more like a real file
        data.extend_from_slice(&[0u8; 1024]);

        data
    }
}

/// Helper macro for creating test assertions with better error messages.
#[macro_export]
macro_rules! assert_status {
    ($response:expr, $expected:expr) => {
        assert_eq!(
            $response.status(),
            $expected,
            "Expected status {}, got {}. Body: {:?}",
            $expected,
            $response.status(),
            $response.text().await
        );
    };
}

/// Helper to extract JSON response body.
#[allow(dead_code)]
pub fn json_body<T: serde::de::DeserializeOwned>(
    response: &axum_test::TestResponse,
) -> T {
    let bytes = response.as_bytes();
    serde_json::from_slice(bytes).expect("Failed to parse JSON response")
}
