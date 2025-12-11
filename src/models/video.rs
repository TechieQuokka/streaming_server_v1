//! Video domain model and related types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Represents a video in the system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Video {
    /// Unique identifier (ULID)
    pub id: String,

    /// Video title
    pub title: String,

    /// Optional description
    pub description: Option<String>,

    /// Tags for categorization
    pub tags: Vec<String>,

    /// Relative path to the video file
    pub file_path: String,

    /// File size in bytes
    pub file_size: u64,

    /// MIME type (e.g., "video/mp4")
    pub mime_type: String,

    /// Duration in seconds
    pub duration_seconds: Option<f64>,

    /// Video width in pixels
    pub width: Option<u32>,

    /// Video height in pixels
    pub height: Option<u32>,

    /// Video codec (e.g., "h264")
    pub codec: Option<String>,

    /// Bitrate in bits per second
    pub bitrate: Option<u64>,

    /// Processing status
    pub status: VideoStatus,

    /// Relative path to thumbnail image
    pub thumbnail_path: Option<String>,

    /// Creation timestamp
    pub created_at: DateTime<Utc>,

    /// Last update timestamp
    pub updated_at: DateTime<Utc>,
}

/// Video processing status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoStatus {
    /// Video is being processed (metadata extraction, thumbnail generation)
    Processing,

    /// Video is ready for streaming
    Ready,

    /// An error occurred during processing
    Error,
}

impl VideoStatus {
    /// Convert status to string for database storage.
    pub fn as_str(&self) -> &'static str {
        match self {
            VideoStatus::Processing => "processing",
            VideoStatus::Ready => "ready",
            VideoStatus::Error => "error",
        }
    }

    /// Parse status from database string.
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "processing" => Some(VideoStatus::Processing),
            "ready" => Some(VideoStatus::Ready),
            "error" => Some(VideoStatus::Error),
            _ => None,
        }
    }
}

impl Default for VideoStatus {
    fn default() -> Self {
        VideoStatus::Processing
    }
}

/// Metadata extracted from a video file using FFprobe.
#[derive(Debug, Clone, Default)]
pub struct VideoMetadata {
    /// Duration in seconds
    pub duration: Option<f64>,

    /// Video width in pixels
    pub width: Option<u32>,

    /// Video height in pixels
    pub height: Option<u32>,

    /// Video codec name
    pub codec: Option<String>,

    /// Bitrate in bits per second
    pub bitrate: Option<u64>,

    /// Detected MIME type
    pub mime_type: String,
}

/// Tag with usage count.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    /// Tag name
    pub name: String,

    /// Number of videos with this tag
    pub count: u64,
}

/// Sort field options for video listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortField {
    /// Sort by creation date
    #[default]
    CreatedAt,

    /// Sort by title
    Title,

    /// Sort by duration
    Duration,

    /// Sort by file size
    Size,
}

impl SortField {
    /// Convert to SQL column name.
    pub fn as_sql(&self) -> &'static str {
        match self {
            SortField::CreatedAt => "created_at",
            SortField::Title => "title",
            SortField::Duration => "duration_seconds",
            SortField::Size => "file_size",
        }
    }
}

/// Sort order options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SortOrder {
    /// Ascending order
    Asc,

    /// Descending order
    #[default]
    Desc,
}

impl SortOrder {
    /// Convert to SQL keyword.
    pub fn as_sql(&self) -> &'static str {
        match self {
            SortOrder::Asc => "ASC",
            SortOrder::Desc => "DESC",
        }
    }
}

/// Library statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryStats {
    /// Total number of videos
    pub total_videos: u64,

    /// Total storage used in bytes
    pub total_size_bytes: u64,

    /// Total duration in seconds
    pub total_duration_seconds: f64,

    /// Number of unique tags
    pub total_tags: u64,
}

impl Video {
    /// Create a new Video with the given ID and title.
    pub fn new(id: String, title: String) -> Self {
        let now = Utc::now();
        Self {
            id,
            title,
            description: None,
            tags: Vec::new(),
            file_path: String::new(),
            file_size: 0,
            mime_type: "video/mp4".to_string(),
            duration_seconds: None,
            width: None,
            height: None,
            codec: None,
            bitrate: None,
            status: VideoStatus::Processing,
            thumbnail_path: None,
            created_at: now,
            updated_at: now,
        }
    }

    /// Get the resolution as a string (e.g., "1920x1080").
    pub fn resolution(&self) -> Option<String> {
        match (self.width, self.height) {
            (Some(w), Some(h)) => Some(format!("{}x{}", w, h)),
            _ => None,
        }
    }

    /// Generate the stream URL for this video.
    pub fn stream_url(&self) -> String {
        format!("/stream/{}", self.id)
    }

    /// Generate the thumbnail URL for this video.
    pub fn thumbnail_url(&self) -> Option<String> {
        self.thumbnail_path.as_ref().map(|_| format!("/thumbnail/{}", self.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_video_status_conversion() {
        assert_eq!(VideoStatus::Processing.as_str(), "processing");
        assert_eq!(VideoStatus::Ready.as_str(), "ready");
        assert_eq!(VideoStatus::Error.as_str(), "error");

        assert_eq!(VideoStatus::from_str("processing"), Some(VideoStatus::Processing));
        assert_eq!(VideoStatus::from_str("READY"), Some(VideoStatus::Ready));
        assert_eq!(VideoStatus::from_str("invalid"), None);
    }

    #[test]
    fn test_video_resolution() {
        let mut video = Video::new("test".to_string(), "Test Video".to_string());
        assert_eq!(video.resolution(), None);

        video.width = Some(1920);
        video.height = Some(1080);
        assert_eq!(video.resolution(), Some("1920x1080".to_string()));
    }

    #[test]
    fn test_sort_field_sql() {
        assert_eq!(SortField::CreatedAt.as_sql(), "created_at");
        assert_eq!(SortField::Title.as_sql(), "title");
        assert_eq!(SortOrder::Asc.as_sql(), "ASC");
        assert_eq!(SortOrder::Desc.as_sql(), "DESC");
    }
}
