//! Service layer - Business logic implementation.
//!
//! This module contains service implementations for:
//! - VideoService: Video CRUD operations and orchestration
//! - MetadataService: FFprobe integration for video metadata
//! - ThumbnailService: FFmpeg thumbnail generation

pub mod error;
pub mod metadata;
pub mod thumbnail;
pub mod video;

pub use error::*;
pub use metadata::FFprobeService;
pub use thumbnail::ThumbnailService;
pub use video::VideoService;
