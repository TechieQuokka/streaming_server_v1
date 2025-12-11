//! OpenAPI documentation for the VOD Streaming API.
//!
//! This module provides Swagger UI and OpenAPI specification generation
//! using the `utoipa` crate.

use utoipa::openapi::security::{Http, HttpAuthScheme, SecurityScheme};
use utoipa::{Modify, OpenApi, ToSchema};

/// OpenAPI documentation for the VOD Streaming API.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "VOD Streaming Server API",
        version = "0.1.0",
        description = "A personal/home media server for Video-on-Demand (VOD) streaming.\n\n## Features\n- Video upload, streaming, and management\n- Full-text search and tag-based filtering\n- Thumbnail generation and serving\n- Library statistics\n\n## Error Handling\nAll errors are returned with a consistent JSON structure:\n```json\n{\n  \"error\": {\n    \"code\": \"ERROR_CODE\",\n    \"message\": \"Human-readable description\",\n    \"status\": 400\n  }\n}\n```",
        license(
            name = "MIT",
            url = "https://opensource.org/licenses/MIT"
        ),
        contact(
            name = "VOD Server Support"
        )
    ),
    servers(
        (url = "http://localhost:8080", description = "Local development server"),
    ),
    paths(
        // Video endpoints
        upload_video,
        list_videos,
        get_video,
        update_video,
        delete_video,
        // Streaming endpoints
        stream_video,
        get_thumbnail,
        regenerate_thumbnail,
        // Search endpoints
        search_videos,
        // Tag endpoints
        list_tags,
        get_tag,
        rename_tag,
        delete_tag,
        bulk_add_tags,
        bulk_remove_tags,
        // Utility endpoints
        get_stats,
        health_check,
    ),
    components(
        schemas(
            VideoResponseSchema,
            PaginatedVideoResponse,
            UpdateVideoRequestSchema,
            ListVideosQuerySchema,
            SearchQuerySchema,
            TagsResponseSchema,
            TagResponseSchema,
            RenameTagRequestSchema,
            BulkTagRequestSchema,
            BulkTagResponseSchema,
            StatsResponseSchema,
            HealthResponseSchema,
            ErrorResponseSchema,
            ErrorBodySchema,
            SortFieldSchema,
            SortOrderSchema,
            VideoStatusSchema,
        )
    ),
    tags(
        (name = "videos", description = "Video management operations"),
        (name = "streaming", description = "Video streaming and thumbnail endpoints"),
        (name = "search", description = "Search and discovery"),
        (name = "tags", description = "Tag management"),
        (name = "utility", description = "Health checks and statistics"),
    ),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

/// Security addon for optional authentication.
struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
            );
        }
    }
}

// =============================================================================
// Schema Definitions (for OpenAPI documentation)
// =============================================================================

/// Video response schema for OpenAPI.
#[derive(ToSchema)]
#[schema(example = json!({
    "id": "01HXYZ123ABC456DEF789",
    "title": "Sample Video",
    "description": "A sample video description",
    "tags": ["tutorial", "rust"],
    "duration_seconds": 3600.5,
    "resolution": "1920x1080",
    "size_bytes": 1073741824,
    "status": "ready",
    "thumbnail_url": "/thumbnail/01HXYZ123ABC456DEF789",
    "stream_url": "/stream/01HXYZ123ABC456DEF789",
    "created_at": "2025-01-15T10:30:00Z",
    "updated_at": "2025-01-15T10:35:00Z"
}))]
pub struct VideoResponseSchema {
    /// Unique video identifier (ULID)
    pub id: String,
    /// Video title
    pub title: String,
    /// Optional video description
    pub description: Option<String>,
    /// List of tags associated with the video
    pub tags: Vec<String>,
    /// Video duration in seconds
    pub duration_seconds: Option<f64>,
    /// Video resolution (e.g., "1920x1080")
    pub resolution: Option<String>,
    /// File size in bytes
    pub size_bytes: u64,
    /// Video processing status (processing, ready, error)
    pub status: String,
    /// URL to fetch thumbnail image
    pub thumbnail_url: Option<String>,
    /// URL to stream the video
    pub stream_url: String,
    /// When the video was uploaded
    pub created_at: String,
    /// When the video was last updated
    pub updated_at: String,
}

/// Paginated video response schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "data": [],
    "total": 100,
    "page": 1,
    "limit": 20,
    "total_pages": 5
}))]
pub struct PaginatedVideoResponse {
    /// List of videos
    pub data: Vec<VideoResponseSchema>,
    /// Total number of videos matching the query
    pub total: u64,
    /// Current page number
    pub page: u32,
    /// Number of items per page
    pub limit: u32,
    /// Total number of pages
    pub total_pages: u32,
}

/// Update video request schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "title": "Updated Title",
    "description": "Updated description",
    "tags": ["new-tag", "another-tag"]
}))]
pub struct UpdateVideoRequestSchema {
    /// New title (optional)
    pub title: Option<String>,
    /// New description (optional, set to null to clear)
    pub description: Option<String>,
    /// New tags (optional, replaces existing tags)
    pub tags: Option<Vec<String>>,
}

/// List videos query parameters schema.
#[derive(ToSchema)]
pub struct ListVideosQuerySchema {
    /// Page number (1-based, default: 1)
    pub page: Option<u32>,
    /// Items per page (default: 20, max: 100)
    pub limit: Option<u32>,
    /// Sort field (created_at, title, duration, size)
    pub sort: Option<String>,
    /// Sort order (asc, desc)
    pub order: Option<String>,
    /// Filter by tag
    pub tag: Option<String>,
    /// Filter by status (processing, ready, error)
    pub status: Option<String>,
}

/// Search query parameters schema.
#[derive(ToSchema)]
pub struct SearchQuerySchema {
    /// Search query string
    pub q: String,
    /// Maximum results to return (default: 20)
    pub limit: Option<u32>,
}

/// Tags response schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "tags": [
        {"name": "tutorial", "count": 15},
        {"name": "rust", "count": 8}
    ],
    "total": 2
}))]
pub struct TagsResponseSchema {
    /// List of tags with usage counts
    pub tags: Vec<TagResponseSchema>,
    /// Total number of unique tags
    pub total: u64,
}

/// Single tag response schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "name": "tutorial",
    "count": 15
}))]
pub struct TagResponseSchema {
    /// Tag name
    pub name: String,
    /// Number of videos with this tag
    pub count: u64,
}

/// Rename tag request schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "old_name": "tutorials",
    "new_name": "tutorial"
}))]
pub struct RenameTagRequestSchema {
    /// Current tag name
    pub old_name: String,
    /// New tag name
    pub new_name: String,
}

/// Bulk tag operation request schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "video_ids": ["01HXYZ123ABC456DEF789", "01HXYZ123ABC456DEF790"],
    "tags": ["featured", "highlight"]
}))]
pub struct BulkTagRequestSchema {
    /// List of video IDs to modify
    pub video_ids: Vec<String>,
    /// Tags to add or remove
    pub tags: Vec<String>,
}

/// Bulk tag operation response schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "affected_videos": 2,
    "tags": ["featured", "highlight"]
}))]
pub struct BulkTagResponseSchema {
    /// Number of videos that were modified
    pub affected_videos: u64,
    /// Tags that were added/removed
    pub tags: Vec<String>,
}

/// Library statistics response schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "total_videos": 50,
    "total_size_bytes": 5368709120_i64,
    "total_duration_seconds": 180000.0,
    "total_tags": 25
}))]
pub struct StatsResponseSchema {
    /// Total number of videos in the library
    pub total_videos: u64,
    /// Total size of all videos in bytes
    pub total_size_bytes: u64,
    /// Total duration of all videos in seconds
    pub total_duration_seconds: f64,
    /// Total number of unique tags
    pub total_tags: u64,
}

/// Health check response schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "status": "ok",
    "version": "0.1.0"
}))]
pub struct HealthResponseSchema {
    /// Server status
    pub status: String,
    /// Server version
    pub version: String,
}

/// Error response schema.
#[derive(ToSchema)]
#[schema(example = json!({
    "error": {
        "code": "VIDEO_NOT_FOUND",
        "message": "Video 01HXYZ123ABC456DEF789 not found",
        "status": 404
    }
}))]
pub struct ErrorResponseSchema {
    /// Error details
    pub error: ErrorBodySchema,
}

/// Error body schema.
#[derive(ToSchema)]
pub struct ErrorBodySchema {
    /// Machine-readable error code
    pub code: String,
    /// Human-readable error message
    pub message: String,
    /// HTTP status code
    pub status: u16,
    /// Additional error details (optional)
    pub details: Option<serde_json::Value>,
    /// Request ID for tracing (optional)
    pub request_id: Option<String>,
}

/// Sort field enumeration.
#[derive(ToSchema)]
pub enum SortFieldSchema {
    #[schema(rename = "created_at")]
    CreatedAt,
    #[schema(rename = "title")]
    Title,
    #[schema(rename = "duration")]
    Duration,
    #[schema(rename = "size")]
    Size,
}

/// Sort order enumeration.
#[derive(ToSchema)]
pub enum SortOrderSchema {
    #[schema(rename = "asc")]
    Asc,
    #[schema(rename = "desc")]
    Desc,
}

/// Video status enumeration.
#[derive(ToSchema)]
pub enum VideoStatusSchema {
    #[schema(rename = "processing")]
    Processing,
    #[schema(rename = "ready")]
    Ready,
    #[schema(rename = "error")]
    Error,
}

// =============================================================================
// Path Definitions (for OpenAPI documentation)
// =============================================================================

/// Upload a new video.
#[utoipa::path(
    post,
    path = "/api/videos",
    tag = "videos",
    request_body(
        content_type = "multipart/form-data",
        description = "Video file and metadata",
    ),
    responses(
        (status = 201, description = "Video uploaded successfully", body = VideoResponseSchema),
        (status = 400, description = "Invalid request", body = ErrorResponseSchema),
        (status = 413, description = "File too large", body = ErrorResponseSchema),
        (status = 415, description = "Unsupported media type", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    ),
    description = "Upload a new video file with metadata.\n\n## Request Body\n- `file` (required): The video file\n- `title` (required): Video title (1-200 characters)\n- `description` (optional): Video description (max 5000 characters)\n- `tags` (optional): JSON array or comma-separated list of tags"
)]
pub fn upload_video() {}

/// List all videos with pagination.
#[utoipa::path(
    get,
    path = "/api/videos",
    tag = "videos",
    params(
        ("page" = Option<u32>, Query, description = "Page number (default: 1)"),
        ("limit" = Option<u32>, Query, description = "Items per page (default: 20, max: 100)"),
        ("sort" = Option<String>, Query, description = "Sort field: created_at, title, duration, size"),
        ("order" = Option<String>, Query, description = "Sort order: asc, desc"),
        ("tag" = Option<String>, Query, description = "Filter by tag"),
        ("status" = Option<String>, Query, description = "Filter by status: processing, ready, error"),
    ),
    responses(
        (status = 200, description = "List of videos", body = PaginatedVideoResponse),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn list_videos() {}

/// Get video details by ID.
#[utoipa::path(
    get,
    path = "/api/videos/{id}",
    tag = "videos",
    params(
        ("id" = String, Path, description = "Video ID (ULID)")
    ),
    responses(
        (status = 200, description = "Video details", body = VideoResponseSchema),
        (status = 404, description = "Video not found", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn get_video() {}

/// Update video metadata.
#[utoipa::path(
    patch,
    path = "/api/videos/{id}",
    tag = "videos",
    params(
        ("id" = String, Path, description = "Video ID (ULID)")
    ),
    request_body = UpdateVideoRequestSchema,
    responses(
        (status = 200, description = "Video updated successfully", body = VideoResponseSchema),
        (status = 400, description = "Invalid request", body = ErrorResponseSchema),
        (status = 404, description = "Video not found", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn update_video() {}

/// Delete a video.
#[utoipa::path(
    delete,
    path = "/api/videos/{id}",
    tag = "videos",
    params(
        ("id" = String, Path, description = "Video ID (ULID)")
    ),
    responses(
        (status = 204, description = "Video deleted successfully"),
        (status = 404, description = "Video not found", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn delete_video() {}

/// Stream video file.
#[utoipa::path(
    get,
    path = "/stream/{id}",
    tag = "streaming",
    params(
        ("id" = String, Path, description = "Video ID (ULID)")
    ),
    responses(
        (status = 200, description = "Video stream", content_type = "video/*"),
        (status = 206, description = "Partial content (range request)"),
        (status = 404, description = "Video not found", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    ),
    description = "Stream video file with support for HTTP range requests.\n\n## Headers\n- `Range`: Specify byte range for partial content (e.g., `bytes=0-1000`)\n\n## Response Headers\n- `Content-Type`: Video MIME type\n- `Content-Length`: File size or range size\n- `Accept-Ranges`: bytes\n- `Content-Range`: For partial responses"
)]
pub fn stream_video() {}

/// Get video thumbnail.
#[utoipa::path(
    get,
    path = "/thumbnail/{id}",
    tag = "streaming",
    params(
        ("id" = String, Path, description = "Video ID (ULID)")
    ),
    responses(
        (status = 200, description = "Thumbnail image", content_type = "image/jpeg"),
        (status = 404, description = "Thumbnail not found", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn get_thumbnail() {}

/// Regenerate video thumbnail.
#[utoipa::path(
    post,
    path = "/thumbnail/{id}/generate",
    tag = "streaming",
    params(
        ("id" = String, Path, description = "Video ID (ULID)")
    ),
    responses(
        (status = 200, description = "Thumbnail regenerated", body = VideoResponseSchema),
        (status = 404, description = "Video not found", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn regenerate_thumbnail() {}

/// Search videos by text.
#[utoipa::path(
    get,
    path = "/api/search",
    tag = "search",
    params(
        ("q" = String, Query, description = "Search query"),
        ("limit" = Option<u32>, Query, description = "Maximum results (default: 20)"),
    ),
    responses(
        (status = 200, description = "Search results", body = Vec<VideoResponseSchema>),
        (status = 400, description = "Invalid query", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    ),
    description = "Full-text search across video titles, descriptions, and tags."
)]
pub fn search_videos() {}

/// List all tags.
#[utoipa::path(
    get,
    path = "/api/tags",
    tag = "tags",
    params(
        ("prefix" = Option<String>, Query, description = "Filter by tag prefix (for autocomplete)"),
        ("min_count" = Option<u64>, Query, description = "Minimum usage count"),
        ("limit" = Option<u32>, Query, description = "Maximum tags to return (default: 100)"),
    ),
    responses(
        (status = 200, description = "List of tags", body = TagsResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn list_tags() {}

/// Get tag details.
#[utoipa::path(
    get,
    path = "/api/tags/{name}",
    tag = "tags",
    params(
        ("name" = String, Path, description = "Tag name")
    ),
    responses(
        (status = 200, description = "Tag details", body = TagResponseSchema),
        (status = 404, description = "Tag not found", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn get_tag() {}

/// Rename a tag across all videos.
#[utoipa::path(
    put,
    path = "/api/tags",
    tag = "tags",
    request_body = RenameTagRequestSchema,
    responses(
        (status = 200, description = "Tag renamed", body = TagResponseSchema),
        (status = 400, description = "Invalid request", body = ErrorResponseSchema),
        (status = 404, description = "Tag not found", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn rename_tag() {}

/// Delete a tag from all videos.
#[utoipa::path(
    delete,
    path = "/api/tags/{name}",
    tag = "tags",
    params(
        ("name" = String, Path, description = "Tag name")
    ),
    responses(
        (status = 200, description = "Tag deleted", body = TagResponseSchema),
        (status = 404, description = "Tag not found", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn delete_tag() {}

/// Bulk add tags to multiple videos.
#[utoipa::path(
    post,
    path = "/api/tags/bulk/add",
    tag = "tags",
    request_body = BulkTagRequestSchema,
    responses(
        (status = 200, description = "Tags added", body = BulkTagResponseSchema),
        (status = 400, description = "Invalid request", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn bulk_add_tags() {}

/// Bulk remove tags from multiple videos.
#[utoipa::path(
    post,
    path = "/api/tags/bulk/remove",
    tag = "tags",
    request_body = BulkTagRequestSchema,
    responses(
        (status = 200, description = "Tags removed", body = BulkTagResponseSchema),
        (status = 400, description = "Invalid request", body = ErrorResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn bulk_remove_tags() {}

/// Get library statistics.
#[utoipa::path(
    get,
    path = "/api/stats",
    tag = "utility",
    responses(
        (status = 200, description = "Library statistics", body = StatsResponseSchema),
        (status = 429, description = "Rate limit exceeded", body = ErrorResponseSchema),
    )
)]
pub fn get_stats() {}

/// Health check endpoint.
#[utoipa::path(
    get,
    path = "/health",
    tag = "utility",
    responses(
        (status = 200, description = "Server is healthy", body = HealthResponseSchema),
    )
)]
pub fn health_check() {}

/// Configure Swagger UI routes.
pub fn swagger_routes() -> utoipa_swagger_ui::SwaggerUi {
    utoipa_swagger_ui::SwaggerUi::new("/swagger-ui")
        .url("/api-docs/openapi.json", ApiDoc::openapi())
}
