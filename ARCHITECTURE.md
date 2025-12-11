# Rust VOD Streaming Server - Architecture Design

## Overview

This document defines the layered architecture for the VOD streaming server, following clean architecture principles with clear separation of concerns.

```
┌────────────────────────────────────────────────────────────────────────────┐
│                              PRESENTATION                                   │
│  ┌──────────────────────────────────────────────────────────────────────┐  │
│  │                         API LAYER                                     │  │
│  │   Handlers │ DTOs │ Extractors │ Routes │ Error Mapping              │  │
│  └──────────────────────────────────────────────────────────────────────┘  │
│                                    │                                        │
│                                    ▼                                        │
│  ┌──────────────────────────────────────────────────────────────────────┐  │
│  │                       SERVICE LAYER                                   │  │
│  │   VideoService │ SearchService │ MetadataService │ ThumbnailService  │  │
│  │                                                                       │  │
│  │   Business Logic │ Orchestration │ Domain Rules │ Background Jobs    │  │
│  └──────────────────────────────────────────────────────────────────────┘  │
│                                    │                                        │
│                                    ▼                                        │
│  ┌──────────────────────────────────────────────────────────────────────┐  │
│  │                       STORAGE LAYER                                   │  │
│  │   VideoRepository │ StorageBackend │ SearchIndex │ FFmpeg Wrapper    │  │
│  │                                                                       │  │
│  │   SQLite │ Local FS │ (Future: S3) │ External Tools                  │  │
│  └──────────────────────────────────────────────────────────────────────┘  │
└────────────────────────────────────────────────────────────────────────────┘
```

---

## Design Principles

### 1. Dependency Inversion
- Higher layers depend on abstractions (traits), not concrete implementations
- Storage layer provides trait implementations
- Services accept trait objects, enabling testing and backend swapping

### 2. Single Responsibility
- Each layer has one reason to change
- API layer: HTTP contract changes
- Service layer: Business rule changes
- Storage layer: Persistence mechanism changes

### 3. Testability
- Each layer can be tested in isolation
- Mock implementations via traits
- Integration tests at layer boundaries

### 4. Error Propagation
- Each layer defines its own error types
- Errors transform at layer boundaries
- API layer converts all errors to HTTP responses

---

## Layer 1: API Layer

### Responsibilities
- HTTP request/response handling
- Request validation and parsing
- Response serialization
- Route configuration
- CORS, authentication middleware
- Error-to-HTTP mapping

### Directory Structure
```
src/api/
├── mod.rs              # Module exports
├── routes.rs           # Router configuration
├── handlers/
│   ├── mod.rs
│   ├── videos.rs       # Video CRUD handlers
│   ├── streaming.rs    # Streaming handler
│   └── search.rs       # Search handlers
├── dto/
│   ├── mod.rs
│   ├── request.rs      # Request DTOs
│   └── response.rs     # Response DTOs
├── extractors/
│   ├── mod.rs
│   └── multipart.rs    # File upload extractor
└── error.rs            # API error types
```

### Key Components

#### DTOs (Data Transfer Objects)
```rust
// src/api/dto/request.rs

/// Request DTO for video upload
#[derive(Debug, Deserialize)]
pub struct UploadVideoRequest {
    pub title: String,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
}

/// Request DTO for updating video
#[derive(Debug, Deserialize)]
pub struct UpdateVideoRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
}

/// Query params for listing videos
#[derive(Debug, Deserialize)]
pub struct ListVideosQuery {
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_limit")]
    pub limit: u32,
    pub sort: Option<SortField>,
    pub order: Option<SortOrder>,
    pub tag: Option<String>,
}

fn default_page() -> u32 { 1 }
fn default_limit() -> u32 { 20 }
```

```rust
// src/api/dto/response.rs

/// Response DTO for a single video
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
        VideoResponse {
            id: v.id.to_string(),
            stream_url: format!("/stream/{}", v.id),
            thumbnail_url: v.thumbnail_path.map(|_| format!("/thumbnail/{}", v.id)),
            resolution: v.width.zip(v.height).map(|(w, h)| format!("{}x{}", w, h)),
            // ... map other fields
        }
    }
}

/// Paginated response wrapper
#[derive(Debug, Serialize)]
pub struct PaginatedResponse<T> {
    pub data: Vec<T>,
    pub total: u64,
    pub page: u32,
    pub limit: u32,
    pub total_pages: u32,
}
```

#### Handlers
```rust
// src/api/handlers/videos.rs

use crate::api::dto::{UploadVideoRequest, VideoResponse, ListVideosQuery, PaginatedResponse};
use crate::api::error::ApiError;
use crate::services::VideoService;
use axum::{
    extract::{Path, Query, State, Multipart},
    Json,
};
use std::sync::Arc;

/// POST /api/videos - Upload a new video
pub async fn upload_video(
    State(video_service): State<Arc<dyn VideoService>>,
    mut multipart: Multipart,
) -> Result<Json<VideoResponse>, ApiError> {
    // Parse multipart form
    let (file_data, request) = parse_upload_multipart(&mut multipart).await?;

    // Delegate to service
    let video = video_service
        .create_video(file_data, request.title, request.description, request.tags)
        .await
        .map_err(ApiError::from)?;

    Ok(Json(VideoResponse::from(video)))
}

/// GET /api/videos - List videos with pagination
pub async fn list_videos(
    State(video_service): State<Arc<dyn VideoService>>,
    Query(query): Query<ListVideosQuery>,
) -> Result<Json<PaginatedResponse<VideoResponse>>, ApiError> {
    let (videos, total) = video_service
        .list_videos(query.page, query.limit, query.sort, query.order, query.tag)
        .await
        .map_err(ApiError::from)?;

    let responses: Vec<VideoResponse> = videos.into_iter().map(Into::into).collect();

    Ok(Json(PaginatedResponse {
        data: responses,
        total,
        page: query.page,
        limit: query.limit,
        total_pages: ((total as f64) / (query.limit as f64)).ceil() as u32,
    }))
}

/// GET /api/videos/:id - Get single video
pub async fn get_video(
    State(video_service): State<Arc<dyn VideoService>>,
    Path(id): Path<String>,
) -> Result<Json<VideoResponse>, ApiError> {
    let video = video_service
        .get_video(&id)
        .await
        .map_err(ApiError::from)?
        .ok_or(ApiError::NotFound("Video not found".into()))?;

    Ok(Json(VideoResponse::from(video)))
}

/// PATCH /api/videos/:id - Update video metadata
pub async fn update_video(
    State(video_service): State<Arc<dyn VideoService>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateVideoRequest>,
) -> Result<Json<VideoResponse>, ApiError> {
    let video = video_service
        .update_video(&id, request.title, request.description, request.tags)
        .await
        .map_err(ApiError::from)?;

    Ok(Json(VideoResponse::from(video)))
}

/// DELETE /api/videos/:id - Delete video
pub async fn delete_video(
    State(video_service): State<Arc<dyn VideoService>>,
    Path(id): Path<String>,
) -> Result<(), ApiError> {
    video_service
        .delete_video(&id)
        .await
        .map_err(ApiError::from)?;

    Ok(())
}
```

#### API Error Types
```rust
// src/api/error.rs

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("File too large")]
    FileTooLarge,

    #[error("Unsupported media type: {0}")]
    UnsupportedMediaType(String),

    #[error("Internal error")]
    Internal(#[from] anyhow::Error),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            ApiError::NotFound(msg) => (StatusCode::NOT_FOUND, msg.clone()),
            ApiError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            ApiError::Validation(msg) => (StatusCode::UNPROCESSABLE_ENTITY, msg.clone()),
            ApiError::FileTooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "File too large".into()),
            ApiError::UnsupportedMediaType(msg) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, msg.clone()),
            ApiError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Internal error".into()),
        };

        let body = Json(json!({
            "error": {
                "code": status.as_u16(),
                "message": message,
            }
        }));

        (status, body).into_response()
    }
}

// Convert service errors to API errors
impl From<ServiceError> for ApiError {
    fn from(err: ServiceError) -> Self {
        match err {
            ServiceError::VideoNotFound(id) => ApiError::NotFound(format!("Video {} not found", id)),
            ServiceError::InvalidInput(msg) => ApiError::BadRequest(msg),
            ServiceError::StorageError(e) => ApiError::Internal(e.into()),
            ServiceError::MetadataExtractionFailed(e) => ApiError::Internal(e.into()),
        }
    }
}
```

#### Router Configuration
```rust
// src/api/routes.rs

use axum::{
    routing::{get, post, patch, delete},
    Router,
};
use tower_http::cors::{CorsLayer, Any};
use std::sync::Arc;

use crate::api::handlers::{videos, streaming, search};
use crate::AppState;

pub fn create_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let api_routes = Router::new()
        // Video CRUD
        .route("/videos", post(videos::upload_video))
        .route("/videos", get(videos::list_videos))
        .route("/videos/:id", get(videos::get_video))
        .route("/videos/:id", patch(videos::update_video))
        .route("/videos/:id", delete(videos::delete_video))
        // Search
        .route("/search", get(search::search_videos))
        .route("/tags", get(search::list_tags))
        // Stats
        .route("/stats", get(videos::get_stats));

    let streaming_routes = Router::new()
        .route("/stream/:id", get(streaming::stream_video))
        .route("/thumbnail/:id", get(streaming::get_thumbnail));

    Router::new()
        .route("/health", get(|| async { "OK" }))
        .nest("/api", api_routes)
        .merge(streaming_routes)
        .layer(cors)
        .with_state(state)
}
```

---

## Layer 2: Service Layer

### Responsibilities
- Business logic implementation
- Workflow orchestration
- Domain rule enforcement
- Transaction boundaries
- Background job triggering
- Cross-cutting concerns (logging, metrics)

### Directory Structure
```
src/services/
├── mod.rs              # Trait definitions & exports
├── video.rs            # VideoService implementation
├── search.rs           # SearchService implementation
├── metadata.rs         # MetadataService implementation
├── thumbnail.rs        # ThumbnailService implementation
└── error.rs            # Service error types
```

### Key Components

#### Service Traits (Abstractions)
```rust
// src/services/mod.rs

use async_trait::async_trait;
use crate::models::{Video, VideoStatus, Tag};
use crate::services::error::ServiceError;

pub type ServiceResult<T> = Result<T, ServiceError>;

/// Core video operations
#[async_trait]
pub trait VideoService: Send + Sync {
    /// Create a new video from uploaded file
    async fn create_video(
        &self,
        file_data: Vec<u8>,
        title: String,
        description: Option<String>,
        tags: Option<Vec<String>>,
    ) -> ServiceResult<Video>;

    /// Get video by ID
    async fn get_video(&self, id: &str) -> ServiceResult<Option<Video>>;

    /// List videos with pagination and filtering
    async fn list_videos(
        &self,
        page: u32,
        limit: u32,
        sort: Option<SortField>,
        order: Option<SortOrder>,
        tag: Option<String>,
    ) -> ServiceResult<(Vec<Video>, u64)>;

    /// Update video metadata
    async fn update_video(
        &self,
        id: &str,
        title: Option<String>,
        description: Option<String>,
        tags: Option<Vec<String>>,
    ) -> ServiceResult<Video>;

    /// Delete video and associated files
    async fn delete_video(&self, id: &str) -> ServiceResult<()>;

    /// Get video file path for streaming
    async fn get_video_file_path(&self, id: &str) -> ServiceResult<Option<String>>;

    /// Get thumbnail file path
    async fn get_thumbnail_path(&self, id: &str) -> ServiceResult<Option<String>>;
}

/// Search operations
#[async_trait]
pub trait SearchService: Send + Sync {
    /// Full-text search
    async fn search(&self, query: &str, limit: u32) -> ServiceResult<Vec<Video>>;

    /// List all tags with counts
    async fn list_tags(&self) -> ServiceResult<Vec<Tag>>;
}

/// Metadata extraction (FFprobe wrapper)
#[async_trait]
pub trait MetadataService: Send + Sync {
    /// Extract metadata from video file
    async fn extract_metadata(&self, file_path: &str) -> ServiceResult<VideoMetadata>;
}

/// Thumbnail generation
#[async_trait]
pub trait ThumbnailService: Send + Sync {
    /// Generate thumbnail from video
    async fn generate_thumbnail(&self, video_path: &str, output_path: &str) -> ServiceResult<()>;
}
```

#### Service Implementation
```rust
// src/services/video.rs

use std::sync::Arc;
use async_trait::async_trait;
use tracing::{info, error, instrument};

use crate::models::{Video, VideoStatus};
use crate::storage::{VideoRepository, StorageBackend};
use crate::services::{
    VideoService, MetadataService, ThumbnailService,
    ServiceResult, ServiceError,
};

pub struct VideoServiceImpl {
    repository: Arc<dyn VideoRepository>,
    storage: Arc<dyn StorageBackend>,
    metadata_service: Arc<dyn MetadataService>,
    thumbnail_service: Arc<dyn ThumbnailService>,
}

impl VideoServiceImpl {
    pub fn new(
        repository: Arc<dyn VideoRepository>,
        storage: Arc<dyn StorageBackend>,
        metadata_service: Arc<dyn MetadataService>,
        thumbnail_service: Arc<dyn ThumbnailService>,
    ) -> Self {
        Self {
            repository,
            storage,
            metadata_service,
            thumbnail_service,
        }
    }
}

#[async_trait]
impl VideoService for VideoServiceImpl {
    #[instrument(skip(self, file_data))]
    async fn create_video(
        &self,
        file_data: Vec<u8>,
        title: String,
        description: Option<String>,
        tags: Option<Vec<String>>,
    ) -> ServiceResult<Video> {
        // 1. Generate unique ID
        let id = ulid::Ulid::new().to_string();
        info!(video_id = %id, "Creating new video");

        // 2. Store the file
        let file_path = self.storage
            .store(&id, &file_data)
            .await
            .map_err(ServiceError::StorageError)?;

        // 3. Extract metadata
        let metadata = self.metadata_service
            .extract_metadata(&file_path)
            .await
            .map_err(|e| {
                error!(error = %e, "Failed to extract metadata");
                ServiceError::MetadataExtractionFailed(e.to_string())
            })?;

        // 4. Create video record with status = Processing
        let video = Video {
            id: id.clone(),
            title,
            description,
            tags: tags.unwrap_or_default(),
            file_path: file_path.clone(),
            file_size: file_data.len() as u64,
            mime_type: metadata.mime_type,
            duration_seconds: metadata.duration,
            width: metadata.width,
            height: metadata.height,
            codec: metadata.codec,
            bitrate: metadata.bitrate,
            status: VideoStatus::Processing,
            thumbnail_path: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };

        self.repository.create(&video).await?;

        // 5. Trigger thumbnail generation (async, don't wait)
        let thumbnail_service = self.thumbnail_service.clone();
        let repository = self.repository.clone();
        let video_id = id.clone();
        let video_path = file_path.clone();

        tokio::spawn(async move {
            let thumbnail_path = format!("thumbnails/{}.jpg", video_id);

            match thumbnail_service.generate_thumbnail(&video_path, &thumbnail_path).await {
                Ok(()) => {
                    // Update video with thumbnail path and set Ready
                    let _ = repository
                        .update_status(&video_id, VideoStatus::Ready)
                        .await;
                    let _ = repository
                        .update_thumbnail(&video_id, Some(thumbnail_path))
                        .await;
                    info!(video_id = %video_id, "Thumbnail generated successfully");
                }
                Err(e) => {
                    error!(video_id = %video_id, error = %e, "Thumbnail generation failed");
                    // Still mark as Ready, just without thumbnail
                    let _ = repository
                        .update_status(&video_id, VideoStatus::Ready)
                        .await;
                }
            }
        });

        info!(video_id = %id, "Video created successfully");
        Ok(video)
    }

    #[instrument(skip(self))]
    async fn get_video(&self, id: &str) -> ServiceResult<Option<Video>> {
        self.repository.find_by_id(id).await.map_err(Into::into)
    }

    #[instrument(skip(self))]
    async fn list_videos(
        &self,
        page: u32,
        limit: u32,
        sort: Option<SortField>,
        order: Option<SortOrder>,
        tag: Option<String>,
    ) -> ServiceResult<(Vec<Video>, u64)> {
        let offset = (page.saturating_sub(1)) * limit;

        let videos = self.repository
            .find_all(offset, limit, sort, order, tag.as_deref())
            .await?;

        let total = self.repository.count(tag.as_deref()).await?;

        Ok((videos, total))
    }

    #[instrument(skip(self))]
    async fn update_video(
        &self,
        id: &str,
        title: Option<String>,
        description: Option<String>,
        tags: Option<Vec<String>>,
    ) -> ServiceResult<Video> {
        // Verify video exists
        let existing = self.repository
            .find_by_id(id)
            .await?
            .ok_or_else(|| ServiceError::VideoNotFound(id.to_string()))?;

        // Update only provided fields
        let updated = Video {
            title: title.unwrap_or(existing.title),
            description: description.or(existing.description),
            tags: tags.unwrap_or(existing.tags),
            updated_at: chrono::Utc::now(),
            ..existing
        };

        self.repository.update(&updated).await?;

        Ok(updated)
    }

    #[instrument(skip(self))]
    async fn delete_video(&self, id: &str) -> ServiceResult<()> {
        // Get video to find file paths
        let video = self.repository
            .find_by_id(id)
            .await?
            .ok_or_else(|| ServiceError::VideoNotFound(id.to_string()))?;

        // Delete from database first
        self.repository.delete(id).await?;

        // Delete video file
        if let Err(e) = self.storage.delete(&video.file_path).await {
            error!(video_id = %id, error = %e, "Failed to delete video file");
            // Don't fail the operation, file cleanup can be handled later
        }

        // Delete thumbnail if exists
        if let Some(thumb_path) = video.thumbnail_path {
            if let Err(e) = self.storage.delete(&thumb_path).await {
                error!(video_id = %id, error = %e, "Failed to delete thumbnail");
            }
        }

        info!(video_id = %id, "Video deleted successfully");
        Ok(())
    }

    async fn get_video_file_path(&self, id: &str) -> ServiceResult<Option<String>> {
        Ok(self.repository
            .find_by_id(id)
            .await?
            .map(|v| v.file_path))
    }

    async fn get_thumbnail_path(&self, id: &str) -> ServiceResult<Option<String>> {
        Ok(self.repository
            .find_by_id(id)
            .await?
            .and_then(|v| v.thumbnail_path))
    }
}
```

#### Service Error Types
```rust
// src/services/error.rs

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("Video not found: {0}")]
    VideoNotFound(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Storage error: {0}")]
    StorageError(#[from] StorageError),

    #[error("Repository error: {0}")]
    RepositoryError(#[from] RepositoryError),

    #[error("Metadata extraction failed: {0}")]
    MetadataExtractionFailed(String),

    #[error("Thumbnail generation failed: {0}")]
    ThumbnailGenerationFailed(String),
}
```

---

## Layer 3: Storage Layer

### Responsibilities
- Data persistence (database operations)
- File system operations
- External tool integration (FFmpeg/FFprobe)
- Connection pooling
- Query building
- Migration management

### Directory Structure
```
src/storage/
├── mod.rs              # Trait definitions & exports
├── repository/
│   ├── mod.rs
│   ├── video.rs        # VideoRepository trait + SQLite impl
│   └── search.rs       # Search index operations
├── file/
│   ├── mod.rs
│   ├── local.rs        # Local filesystem storage
│   └── s3.rs           # (Future) S3 storage
├── ffmpeg/
│   ├── mod.rs
│   ├── probe.rs        # FFprobe wrapper
│   └── thumbnail.rs    # FFmpeg thumbnail generation
├── error.rs            # Storage error types
└── migrations/
    ├── mod.rs
    └── 001_initial.sql
```

### Key Components

#### Storage Traits
```rust
// src/storage/mod.rs

use async_trait::async_trait;
use crate::models::Video;
use crate::storage::error::{RepositoryError, StorageError};

/// Video metadata persistence
#[async_trait]
pub trait VideoRepository: Send + Sync {
    async fn create(&self, video: &Video) -> Result<(), RepositoryError>;
    async fn find_by_id(&self, id: &str) -> Result<Option<Video>, RepositoryError>;
    async fn find_all(
        &self,
        offset: u32,
        limit: u32,
        sort: Option<SortField>,
        order: Option<SortOrder>,
        tag: Option<&str>,
    ) -> Result<Vec<Video>, RepositoryError>;
    async fn count(&self, tag: Option<&str>) -> Result<u64, RepositoryError>;
    async fn update(&self, video: &Video) -> Result<(), RepositoryError>;
    async fn delete(&self, id: &str) -> Result<(), RepositoryError>;
    async fn update_status(&self, id: &str, status: VideoStatus) -> Result<(), RepositoryError>;
    async fn update_thumbnail(&self, id: &str, path: Option<String>) -> Result<(), RepositoryError>;
}

/// Full-text search index
#[async_trait]
pub trait SearchIndex: Send + Sync {
    async fn index_video(&self, video: &Video) -> Result<(), RepositoryError>;
    async fn search(&self, query: &str, limit: u32) -> Result<Vec<String>, RepositoryError>;
    async fn remove(&self, id: &str) -> Result<(), RepositoryError>;
}

/// File storage abstraction
#[async_trait]
pub trait StorageBackend: Send + Sync {
    /// Store file data, returns the storage path
    async fn store(&self, id: &str, data: &[u8]) -> Result<String, StorageError>;

    /// Retrieve file as a stream
    async fn get_file(&self, path: &str) -> Result<tokio::fs::File, StorageError>;

    /// Get file size
    async fn get_size(&self, path: &str) -> Result<u64, StorageError>;

    /// Delete a file
    async fn delete(&self, path: &str) -> Result<(), StorageError>;

    /// Check if file exists
    async fn exists(&self, path: &str) -> Result<bool, StorageError>;
}
```

#### SQLite Repository Implementation
```rust
// src/storage/repository/video.rs

use async_trait::async_trait;
use sqlx::{SqlitePool, Row};
use crate::models::{Video, VideoStatus};
use crate::storage::{VideoRepository, RepositoryError};

pub struct SqliteVideoRepository {
    pool: SqlitePool,
}

impl SqliteVideoRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn migrate(&self) -> Result<(), RepositoryError> {
        sqlx::migrate!("./migrations")
            .run(&self.pool)
            .await
            .map_err(|e| RepositoryError::Migration(e.to_string()))?;
        Ok(())
    }
}

#[async_trait]
impl VideoRepository for SqliteVideoRepository {
    async fn create(&self, video: &Video) -> Result<(), RepositoryError> {
        let mut tx = self.pool.begin().await?;

        // Insert video
        sqlx::query(r#"
            INSERT INTO videos (
                id, title, description, file_path, file_size, mime_type,
                duration_seconds, width, height, codec, bitrate,
                status, thumbnail_path, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#)
        .bind(&video.id)
        .bind(&video.title)
        .bind(&video.description)
        .bind(&video.file_path)
        .bind(video.file_size as i64)
        .bind(&video.mime_type)
        .bind(video.duration_seconds)
        .bind(video.width.map(|w| w as i32))
        .bind(video.height.map(|h| h as i32))
        .bind(&video.codec)
        .bind(video.bitrate.map(|b| b as i64))
        .bind(video.status.as_str())
        .bind(&video.thumbnail_path)
        .bind(video.created_at.to_rfc3339())
        .bind(video.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        // Insert tags
        for tag in &video.tags {
            sqlx::query("INSERT INTO video_tags (video_id, tag) VALUES (?, ?)")
                .bind(&video.id)
                .bind(tag)
                .execute(&mut *tx)
                .await?;
        }

        // Update FTS index
        sqlx::query(r#"
            INSERT INTO videos_fts (rowid, title, description)
            SELECT rowid, title, description FROM videos WHERE id = ?
        "#)
        .bind(&video.id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<Video>, RepositoryError> {
        let row = sqlx::query(r#"
            SELECT v.*, GROUP_CONCAT(t.tag) as tags
            FROM videos v
            LEFT JOIN video_tags t ON v.id = t.video_id
            WHERE v.id = ?
            GROUP BY v.id
        "#)
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| video_from_row(r)))
    }

    async fn find_all(
        &self,
        offset: u32,
        limit: u32,
        sort: Option<SortField>,
        order: Option<SortOrder>,
        tag: Option<&str>,
    ) -> Result<Vec<Video>, RepositoryError> {
        let sort_field = sort.unwrap_or(SortField::CreatedAt).as_sql();
        let sort_order = order.unwrap_or(SortOrder::Desc).as_sql();

        let query = if let Some(tag) = tag {
            sqlx::query(&format!(r#"
                SELECT v.*, GROUP_CONCAT(t.tag) as tags
                FROM videos v
                JOIN video_tags t ON v.id = t.video_id
                WHERE t.tag = ?
                GROUP BY v.id
                ORDER BY {} {}
                LIMIT ? OFFSET ?
            "#, sort_field, sort_order))
            .bind(tag)
            .bind(limit)
            .bind(offset)
        } else {
            sqlx::query(&format!(r#"
                SELECT v.*, GROUP_CONCAT(t.tag) as tags
                FROM videos v
                LEFT JOIN video_tags t ON v.id = t.video_id
                GROUP BY v.id
                ORDER BY {} {}
                LIMIT ? OFFSET ?
            "#, sort_field, sort_order))
            .bind(limit)
            .bind(offset)
        };

        let rows = query.fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(video_from_row).collect())
    }

    async fn count(&self, tag: Option<&str>) -> Result<u64, RepositoryError> {
        let count: (i64,) = if let Some(tag) = tag {
            sqlx::query_as("SELECT COUNT(DISTINCT video_id) FROM video_tags WHERE tag = ?")
                .bind(tag)
                .fetch_one(&self.pool)
                .await?
        } else {
            sqlx::query_as("SELECT COUNT(*) FROM videos")
                .fetch_one(&self.pool)
                .await?
        };

        Ok(count.0 as u64)
    }

    async fn update(&self, video: &Video) -> Result<(), RepositoryError> {
        let mut tx = self.pool.begin().await?;

        sqlx::query(r#"
            UPDATE videos SET
                title = ?, description = ?, updated_at = ?
            WHERE id = ?
        "#)
        .bind(&video.title)
        .bind(&video.description)
        .bind(video.updated_at.to_rfc3339())
        .bind(&video.id)
        .execute(&mut *tx)
        .await?;

        // Replace tags
        sqlx::query("DELETE FROM video_tags WHERE video_id = ?")
            .bind(&video.id)
            .execute(&mut *tx)
            .await?;

        for tag in &video.tags {
            sqlx::query("INSERT INTO video_tags (video_id, tag) VALUES (?, ?)")
                .bind(&video.id)
                .bind(tag)
                .execute(&mut *tx)
                .await?;
        }

        // Update FTS
        sqlx::query("DELETE FROM videos_fts WHERE rowid = (SELECT rowid FROM videos WHERE id = ?)")
            .bind(&video.id)
            .execute(&mut *tx)
            .await?;

        sqlx::query(r#"
            INSERT INTO videos_fts (rowid, title, description)
            SELECT rowid, title, description FROM videos WHERE id = ?
        "#)
        .bind(&video.id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    async fn delete(&self, id: &str) -> Result<(), RepositoryError> {
        sqlx::query("DELETE FROM videos WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn update_status(&self, id: &str, status: VideoStatus) -> Result<(), RepositoryError> {
        sqlx::query("UPDATE videos SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn update_thumbnail(&self, id: &str, path: Option<String>) -> Result<(), RepositoryError> {
        sqlx::query("UPDATE videos SET thumbnail_path = ?, updated_at = ? WHERE id = ?")
            .bind(path)
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
```

#### Local File Storage Implementation
```rust
// src/storage/file/local.rs

use async_trait::async_trait;
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::AsyncWriteExt;

use crate::storage::{StorageBackend, StorageError};

pub struct LocalStorage {
    base_path: PathBuf,
}

impl LocalStorage {
    pub async fn new(base_path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let base_path = base_path.as_ref().to_path_buf();

        // Ensure directories exist
        fs::create_dir_all(base_path.join("videos")).await?;
        fs::create_dir_all(base_path.join("thumbnails")).await?;

        Ok(Self { base_path })
    }

    fn resolve_path(&self, relative_path: &str) -> PathBuf {
        self.base_path.join(relative_path)
    }
}

#[async_trait]
impl StorageBackend for LocalStorage {
    async fn store(&self, id: &str, data: &[u8]) -> Result<String, StorageError> {
        // Detect extension from magic bytes
        let extension = detect_video_extension(data)?;
        let relative_path = format!("videos/{}.{}", id, extension);
        let full_path = self.resolve_path(&relative_path);

        let mut file = fs::File::create(&full_path).await?;
        file.write_all(data).await?;
        file.sync_all().await?;

        Ok(relative_path)
    }

    async fn get_file(&self, path: &str) -> Result<fs::File, StorageError> {
        let full_path = self.resolve_path(path);

        if !full_path.starts_with(&self.base_path) {
            return Err(StorageError::PathTraversal);
        }

        fs::File::open(full_path)
            .await
            .map_err(|e| StorageError::FileNotFound(e.to_string()))
    }

    async fn get_size(&self, path: &str) -> Result<u64, StorageError> {
        let full_path = self.resolve_path(path);
        let metadata = fs::metadata(full_path).await?;
        Ok(metadata.len())
    }

    async fn delete(&self, path: &str) -> Result<(), StorageError> {
        let full_path = self.resolve_path(path);

        if !full_path.starts_with(&self.base_path) {
            return Err(StorageError::PathTraversal);
        }

        fs::remove_file(full_path).await?;
        Ok(())
    }

    async fn exists(&self, path: &str) -> Result<bool, StorageError> {
        let full_path = self.resolve_path(path);
        Ok(full_path.exists())
    }
}

fn detect_video_extension(data: &[u8]) -> Result<&'static str, StorageError> {
    if data.len() < 12 {
        return Err(StorageError::InvalidFileFormat);
    }

    // Check magic bytes
    match &data[..12] {
        // MP4/MOV (ftyp box)
        d if &d[4..8] == b"ftyp" => Ok("mp4"),
        // WebM/MKV (EBML header)
        d if &d[..4] == &[0x1A, 0x45, 0xDF, 0xA3] => Ok("mkv"),
        // AVI (RIFF....AVI)
        d if &d[..4] == b"RIFF" && &d[8..12] == b"AVI " => Ok("avi"),
        _ => Err(StorageError::InvalidFileFormat),
    }
}
```

#### FFmpeg Integration
```rust
// src/storage/ffmpeg/probe.rs

use async_trait::async_trait;
use serde::Deserialize;
use tokio::process::Command;

use crate::services::{MetadataService, ServiceResult, ServiceError};

#[derive(Debug, Deserialize)]
struct FFprobeOutput {
    format: FFprobeFormat,
    streams: Vec<FFprobeStream>,
}

#[derive(Debug, Deserialize)]
struct FFprobeFormat {
    duration: Option<String>,
    size: Option<String>,
    bit_rate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FFprobeStream {
    codec_type: String,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

pub struct FFprobeMetadataService {
    ffprobe_path: String,
}

impl FFprobeMetadataService {
    pub fn new(ffprobe_path: String) -> Self {
        Self { ffprobe_path }
    }
}

#[async_trait]
impl MetadataService for FFprobeMetadataService {
    async fn extract_metadata(&self, file_path: &str) -> ServiceResult<VideoMetadata> {
        let output = Command::new(&self.ffprobe_path)
            .args([
                "-v", "quiet",
                "-print_format", "json",
                "-show_format",
                "-show_streams",
                file_path,
            ])
            .output()
            .await
            .map_err(|e| ServiceError::MetadataExtractionFailed(e.to_string()))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ServiceError::MetadataExtractionFailed(stderr.to_string()));
        }

        let probe: FFprobeOutput = serde_json::from_slice(&output.stdout)
            .map_err(|e| ServiceError::MetadataExtractionFailed(e.to_string()))?;

        // Find video stream
        let video_stream = probe.streams.iter()
            .find(|s| s.codec_type == "video");

        Ok(VideoMetadata {
            duration: probe.format.duration
                .and_then(|d| d.parse::<f64>().ok()),
            width: video_stream.and_then(|s| s.width),
            height: video_stream.and_then(|s| s.height),
            codec: video_stream.and_then(|s| s.codec_name.clone()),
            bitrate: probe.format.bit_rate
                .and_then(|b| b.parse::<u64>().ok()),
            mime_type: detect_mime_type(file_path),
        })
    }
}

fn detect_mime_type(path: &str) -> String {
    mime_guess::from_path(path)
        .first()
        .map(|m| m.to_string())
        .unwrap_or_else(|| "video/mp4".to_string())
}
```

#### Storage Error Types
```rust
// src/storage/error.rs

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Migration error: {0}")]
    Migration(String),

    #[error("Record not found")]
    NotFound,
}

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("File not found: {0}")]
    FileNotFound(String),

    #[error("Path traversal attempt detected")]
    PathTraversal,

    #[error("Invalid file format")]
    InvalidFileFormat,
}
```

---

## Dependency Injection

### Application State
```rust
// src/state.rs

use std::sync::Arc;
use crate::services::{VideoService, SearchService};

#[derive(Clone)]
pub struct AppState {
    pub video_service: Arc<dyn VideoService>,
    pub search_service: Arc<dyn SearchService>,
}
```

### Wiring in main.rs
```rust
// src/main.rs

use std::sync::Arc;
use sqlx::sqlite::SqlitePoolOptions;

mod api;
mod services;
mod storage;
mod models;
mod config;
mod state;

use config::Config;
use state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    // Load configuration
    let config = Config::load()?;

    // === STORAGE LAYER ===

    // Database connection pool
    let db_pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&config.database.url)
        .await?;

    // Repositories
    let video_repository = Arc::new(
        storage::SqliteVideoRepository::new(db_pool.clone())
    );
    video_repository.migrate().await?;

    // File storage
    let file_storage = Arc::new(
        storage::LocalStorage::new(&config.storage.base_path).await?
    );

    // FFmpeg services
    let metadata_service = Arc::new(
        storage::FFprobeMetadataService::new(config.ffmpeg.ffprobe_path.clone())
    );

    let thumbnail_service = Arc::new(
        storage::FFmpegThumbnailService::new(
            config.ffmpeg.ffmpeg_path.clone(),
            config.ffmpeg.thumbnail_time.clone(),
            config.ffmpeg.thumbnail_width,
        )
    );

    // === SERVICE LAYER ===

    let video_service: Arc<dyn services::VideoService> = Arc::new(
        services::VideoServiceImpl::new(
            video_repository.clone(),
            file_storage.clone(),
            metadata_service,
            thumbnail_service,
        )
    );

    let search_service: Arc<dyn services::SearchService> = Arc::new(
        services::SearchServiceImpl::new(video_repository.clone())
    );

    // === API LAYER ===

    let state = AppState {
        video_service,
        search_service,
    };

    let app = api::create_router(state);

    // Start server
    let addr = format!("{}:{}", config.server.host, config.server.port);
    tracing::info!("Starting server on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
```

---

## Layer Interaction Diagram

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                              REQUEST FLOW                                    │
└─────────────────────────────────────────────────────────────────────────────┘

  HTTP Request: POST /api/videos
        │
        ▼
┌───────────────────────────────────────────────────────────────────────────┐
│ API LAYER                                                                  │
│                                                                            │
│  1. Axum extracts multipart form data                                     │
│  2. Handler parses UploadVideoRequest DTO                                 │
│  3. Validates input (title required, file size limit)                     │
│  4. Calls video_service.create_video(...)                                 │
│                                                                            │
│  UploadVideoRequest ──────────────────────────▶                           │
└───────────────────────────────────────────────────────────────────────────┘
        │
        │  ServiceResult<Video>
        ▼
┌───────────────────────────────────────────────────────────────────────────┐
│ SERVICE LAYER                                                              │
│                                                                            │
│  VideoService.create_video():                                              │
│                                                                            │
│  1. Generate ULID for video                                               │
│  2. storage.store(id, file_data)           ──────────┐                    │
│  3. metadata_service.extract_metadata(path) ─────────┼──▶ Storage Layer   │
│  4. repository.create(video)               ──────────┘                    │
│  5. Spawn thumbnail generation task                                        │
│  6. Return Video domain model                                              │
│                                                                            │
└───────────────────────────────────────────────────────────────────────────┘
        │
        │  Repository/Storage calls
        ▼
┌───────────────────────────────────────────────────────────────────────────┐
│ STORAGE LAYER                                                              │
│                                                                            │
│  LocalStorage.store():                                                     │
│    - Detect file type from magic bytes                                    │
│    - Write to data/videos/{id}.{ext}                                      │
│    - Return relative path                                                  │
│                                                                            │
│  FFprobeMetadataService.extract_metadata():                               │
│    - Spawn ffprobe process                                                │
│    - Parse JSON output                                                     │
│    - Return VideoMetadata                                                  │
│                                                                            │
│  SqliteVideoRepository.create():                                          │
│    - Begin transaction                                                     │
│    - INSERT into videos table                                             │
│    - INSERT tags into video_tags                                          │
│    - UPDATE FTS index                                                      │
│    - Commit transaction                                                    │
│                                                                            │
└───────────────────────────────────────────────────────────────────────────┘
        │
        │  Video domain model
        ▼
┌───────────────────────────────────────────────────────────────────────────┐
│ API LAYER (Response)                                                       │
│                                                                            │
│  5. Convert Video to VideoResponse DTO                                    │
│  6. Add stream_url, thumbnail_url                                         │
│  7. Serialize to JSON                                                      │
│  8. Return 201 Created with body                                          │
│                                                                            │
└───────────────────────────────────────────────────────────────────────────┘
        │
        ▼
  HTTP Response: 201 Created
  {
    "id": "01HXYZ...",
    "title": "My Video",
    "status": "processing",
    ...
  }
```

---

## Testing Strategy

### Unit Tests (Per Layer)

```rust
// Service layer test with mock repository
#[tokio::test]
async fn test_create_video_success() {
    let mock_repo = MockVideoRepository::new();
    let mock_storage = MockStorageBackend::new();
    let mock_metadata = MockMetadataService::new();
    let mock_thumbnail = MockThumbnailService::new();

    mock_storage.expect_store()
        .returning(|_, _| Ok("videos/test.mp4".to_string()));

    mock_metadata.expect_extract_metadata()
        .returning(|_| Ok(VideoMetadata::default()));

    mock_repo.expect_create()
        .returning(|_| Ok(()));

    let service = VideoServiceImpl::new(
        Arc::new(mock_repo),
        Arc::new(mock_storage),
        Arc::new(mock_metadata),
        Arc::new(mock_thumbnail),
    );

    let result = service.create_video(
        vec![0u8; 100],
        "Test Video".to_string(),
        None,
        None,
    ).await;

    assert!(result.is_ok());
}
```

### Integration Tests

```rust
// Full stack test with real SQLite
#[tokio::test]
async fn test_video_upload_flow() {
    let app = create_test_app().await;

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/videos")
                .header("content-type", "multipart/form-data; boundary=---")
                .body(create_multipart_body())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::CREATED);
}
```

---

## Summary

| Layer | Responsibility | Key Types | Dependencies |
|-------|----------------|-----------|--------------|
| **API** | HTTP handling, DTOs, routing | `ApiError`, `VideoResponse`, handlers | Service traits |
| **Service** | Business logic, orchestration | `ServiceError`, `VideoService` trait | Storage traits |
| **Storage** | Persistence, external tools | `RepositoryError`, `StorageError`, repository/storage traits | SQLite, filesystem, FFmpeg |

This architecture enables:
- **Testability**: Mock any layer for unit testing
- **Flexibility**: Swap implementations (e.g., LocalStorage → S3Storage)
- **Maintainability**: Clear boundaries, single responsibility
- **Scalability**: Services can be split into microservices later

---

*Architecture Design Document - Rust VOD Streaming Server*
