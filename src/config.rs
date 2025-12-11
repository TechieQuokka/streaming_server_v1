//! Configuration management for the VOD streaming server.
//!
//! Loads configuration from files and environment variables using a layered approach.

use config::{Config as ConfigBuilder, ConfigError, Environment, File};
use serde::Deserialize;
use std::path::PathBuf;

/// Root configuration structure
#[derive(Debug, Deserialize, Clone)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub storage: StorageConfig,
    pub database: DatabaseConfig,
    pub upload: UploadConfig,
    pub ffmpeg: FfmpegConfig,
    pub logging: LoggingConfig,
    #[serde(default)]
    pub rate_limit: RateLimitConfig,
    #[serde(default)]
    pub cors: CorsConfig,
}

/// Server configuration
#[derive(Debug, Deserialize, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

/// Storage configuration
#[derive(Debug, Deserialize, Clone)]
pub struct StorageConfig {
    #[serde(rename = "type")]
    pub storage_type: String,
    pub base_path: PathBuf,
    pub videos_dir: String,
    pub thumbnails_dir: String,
}

/// Database configuration
#[derive(Debug, Deserialize, Clone)]
pub struct DatabaseConfig {
    pub url: String,
}

/// Upload configuration
#[derive(Debug, Deserialize, Clone)]
pub struct UploadConfig {
    pub max_file_size: u64,
    pub allowed_extensions: Vec<String>,
    pub temp_dir: PathBuf,
}

/// FFmpeg/FFprobe configuration
#[derive(Debug, Deserialize, Clone)]
pub struct FfmpegConfig {
    pub ffprobe_path: String,
    pub ffmpeg_path: String,
    pub thumbnail_time: String,
    pub thumbnail_width: u32,
}

/// Logging configuration
#[derive(Debug, Deserialize, Clone)]
pub struct LoggingConfig {
    pub level: String,
    pub format: String,
}

/// Rate limiting configuration
#[derive(Debug, Deserialize, Clone)]
pub struct RateLimitConfig {
    /// Whether rate limiting is enabled
    #[serde(default = "default_rate_limit_enabled")]
    pub enabled: bool,
    /// Maximum requests per second per IP
    #[serde(default = "default_requests_per_second")]
    pub requests_per_second: u32,
    /// Burst size (maximum tokens)
    #[serde(default = "default_burst_size")]
    pub burst_size: u32,
    /// Cleanup interval for stale limiters (seconds)
    #[serde(default = "default_cleanup_interval")]
    pub cleanup_interval_secs: u64,
    /// Whether to trust X-Forwarded-For header for client IP detection.
    /// WARNING: Only enable this when behind a trusted reverse proxy (nginx, cloudflare, etc.)
    /// that properly sets this header. Enabling without a proxy allows IP spoofing.
    #[serde(default)]
    pub trust_proxy_headers: bool,
}

fn default_rate_limit_enabled() -> bool {
    true
}

fn default_requests_per_second() -> u32 {
    100
}

fn default_burst_size() -> u32 {
    50
}

fn default_cleanup_interval() -> u64 {
    300
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            enabled: default_rate_limit_enabled(),
            requests_per_second: default_requests_per_second(),
            burst_size: default_burst_size(),
            cleanup_interval_secs: default_cleanup_interval(),
            trust_proxy_headers: false,
        }
    }
}

/// CORS configuration
#[derive(Debug, Deserialize, Clone)]
pub struct CorsConfig {
    /// Allowed origins (if empty, allows only same-origin requests; use ["*"] for any origin - NOT recommended for production)
    #[serde(default = "default_cors_origins")]
    pub allowed_origins: Vec<String>,
    /// Whether to allow credentials (cookies, authorization headers)
    #[serde(default)]
    pub allow_credentials: bool,
    /// Max age for preflight cache in seconds
    #[serde(default = "default_cors_max_age")]
    pub max_age_secs: u64,
}

fn default_cors_origins() -> Vec<String> {
    // Default to localhost origins for development safety
    vec![
        "http://localhost:3000".to_string(),
        "http://localhost:8080".to_string(),
        "http://127.0.0.1:3000".to_string(),
        "http://127.0.0.1:8080".to_string(),
    ]
}

fn default_cors_max_age() -> u64 {
    3600 // 1 hour
}

impl Default for CorsConfig {
    fn default() -> Self {
        Self {
            allowed_origins: default_cors_origins(),
            allow_credentials: false,
            max_age_secs: default_cors_max_age(),
        }
    }
}

impl AppConfig {
    /// Load configuration from files and environment variables.
    ///
    /// Configuration is loaded in the following order (later sources override earlier):
    /// 1. `config/default.toml` - Default configuration
    /// 2. `config/local.toml` - Local overrides (optional, gitignored)
    /// 3. Environment variables with `APP_` prefix
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use streaming_server_v1::config::AppConfig;
    ///
    /// let config = AppConfig::load().expect("Failed to load configuration");
    /// println!("Server will listen on {}:{}", config.server.host, config.server.port);
    /// ```
    pub fn load() -> Result<Self, ConfigError> {
        let builder = ConfigBuilder::builder()
            // Load default configuration
            .add_source(File::with_name("config/default"))
            // Load local overrides (optional)
            .add_source(File::with_name("config/local").required(false))
            // Override with environment variables (APP_ prefix)
            // e.g., APP_SERVER__PORT=3000 sets server.port
            .add_source(
                Environment::with_prefix("APP")
                    .separator("__")
                    .try_parsing(true),
            );

        builder.build()?.try_deserialize()
    }

    /// Get the full path to the videos directory
    pub fn videos_path(&self) -> PathBuf {
        self.storage.base_path.join(&self.storage.videos_dir)
    }

    /// Get the full path to the thumbnails directory
    pub fn thumbnails_path(&self) -> PathBuf {
        self.storage.base_path.join(&self.storage.thumbnails_dir)
    }

    /// Get the server address as a string
    pub fn server_addr(&self) -> String {
        format!("{}:{}", self.server.host, self.server.port)
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            // Default to localhost for security - use 0.0.0.0 in config for network access
            host: "127.0.0.1".to_string(),
            port: 8080,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_addr() {
        let config = ServerConfig {
            host: "127.0.0.1".to_string(),
            port: 3000,
        };

        let app_config = AppConfig {
            server: config,
            storage: StorageConfig {
                storage_type: "local".to_string(),
                base_path: PathBuf::from("./data"),
                videos_dir: "videos".to_string(),
                thumbnails_dir: "thumbnails".to_string(),
            },
            database: DatabaseConfig {
                url: "sqlite:./data/db.sqlite".to_string(),
            },
            upload: UploadConfig {
                max_file_size: 1024,
                allowed_extensions: vec!["mp4".to_string()],
                temp_dir: PathBuf::from("./data/temp"),
            },
            ffmpeg: FfmpegConfig {
                ffprobe_path: "ffprobe".to_string(),
                ffmpeg_path: "ffmpeg".to_string(),
                thumbnail_time: "00:00:05".to_string(),
                thumbnail_width: 320,
            },
            logging: LoggingConfig {
                level: "info".to_string(),
                format: "pretty".to_string(),
            },
            rate_limit: RateLimitConfig::default(),
            cors: CorsConfig::default(),
        };

        assert_eq!(app_config.server_addr(), "127.0.0.1:3000");
    }
}
