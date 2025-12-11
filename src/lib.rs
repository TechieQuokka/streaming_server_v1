//! # Rust VOD Streaming Server
//!
//! A personal/home media server for Video-on-Demand (VOD) streaming.
//!
//! ## Architecture
//!
//! The server follows a layered architecture:
//!
//! - **API Layer** (`api`): HTTP request handling, DTOs, routing
//! - **Service Layer** (`services`): Business logic, orchestration
//! - **Storage Layer** (`storage`): Database operations, file storage, FFmpeg integration
//!
//! ## Modules
//!
//! - `config`: Configuration management
//! - `error`: Application-wide error types
//! - `models`: Domain models
//! - `db`: Database connection and migrations
//! - `state`: Shared application state
//! - `logging`: Tracing/logging setup

pub mod api;
pub mod config;
pub mod db;
pub mod error;
pub mod logging;
pub mod models;
pub mod services;
pub mod state;
pub mod storage;

pub use config::AppConfig;
pub use error::{AppError, AppResult, ErrorBody, ErrorResponse, ServiceError};
pub use state::AppState;
