//! Response DTOs for API endpoints.

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::models::{LibraryStats, Tag, Video};

/// Response DTO for a single video.
#[derive(Debug, Serialize)]
pub struct VideoResponse {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub duration_seconds: Option<f64>,
    pub resolution: Option<String>,
    pub size_bytes: u64,
    pub status: String,
    pub thumbnail_url: Option<String>,
    pub stream_url: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Video> for VideoResponse {
    fn from(v: Video) -> Self {
        // Compute derived fields before moving owned data
        let resolution = v.resolution();
        let thumbnail_url = v.thumbnail_url();
        let stream_url = v.stream_url();

        VideoResponse {
            id: v.id,
            title: v.title,
            description: v.description,
            tags: v.tags,
            duration_seconds: v.duration_seconds,
            resolution,
            size_bytes: v.file_size,
            status: v.status.as_str().to_string(),
            thumbnail_url,
            stream_url,
            created_at: v.created_at,
            updated_at: v.updated_at,
        }
    }
}

/// Paginated response wrapper.
#[derive(Debug, Serialize)]
pub struct PaginatedResponse<T> {
    pub data: Vec<T>,
    pub total: u64,
    pub page: u32,
    pub limit: u32,
    pub total_pages: u32,
}

impl<T> PaginatedResponse<T> {
    pub fn new(data: Vec<T>, total: u64, page: u32, limit: u32) -> Self {
        let total_pages = if limit > 0 {
            ((total as f64) / (limit as f64)).ceil() as u32
        } else {
            0
        };

        Self {
            data,
            total,
            page,
            limit,
            total_pages,
        }
    }
}

/// Response DTO for tags list.
#[derive(Debug, Serialize)]
pub struct TagsResponse {
    pub tags: Vec<Tag>,
    pub total: u64,
}

/// Response for a single tag operation.
#[derive(Debug, Serialize)]
pub struct TagResponse {
    pub name: String,
    pub count: u64,
}

impl From<Tag> for TagResponse {
    fn from(tag: Tag) -> Self {
        TagResponse {
            name: tag.name,
            count: tag.count,
        }
    }
}

/// Response for bulk tag operations.
#[derive(Debug, Serialize)]
pub struct BulkTagResponse {
    pub affected_videos: u64,
    pub tags: Vec<String>,
}

/// Response DTO for library statistics.
#[derive(Debug, Serialize)]
pub struct StatsResponse {
    pub total_videos: u64,
    pub total_size_bytes: u64,
    pub total_duration_seconds: f64,
    pub total_tags: u64,
}

impl From<LibraryStats> for StatsResponse {
    fn from(stats: LibraryStats) -> Self {
        StatsResponse {
            total_videos: stats.total_videos,
            total_size_bytes: stats.total_size_bytes,
            total_duration_seconds: stats.total_duration_seconds,
            total_tags: stats.total_tags,
        }
    }
}

/// Health check response.
#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
}

impl Default for HealthResponse {
    fn default() -> Self {
        Self {
            status: "ok".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

/// Error response format.
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: ErrorDetail,
}

#[derive(Debug, Serialize)]
pub struct ErrorDetail {
    pub code: u16,
    pub message: String,
}

impl ErrorResponse {
    pub fn new(code: u16, message: impl Into<String>) -> Self {
        Self {
            error: ErrorDetail {
                code,
                message: message.into(),
            },
        }
    }
}
