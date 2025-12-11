//! Storage layer - Data persistence and external tool integration.
//!
//! This module contains:
//! - Repository traits and implementations for database operations
//! - File storage backends (local filesystem, future S3)
//! - FFmpeg/FFprobe wrappers

pub mod error;
pub mod file;
pub mod repository;

pub use error::*;
pub use file::local::LocalStorage;
pub use repository::video::SqliteVideoRepository;
