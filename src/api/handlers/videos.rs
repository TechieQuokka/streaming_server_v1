//! Video CRUD handlers.

use axum::{
    extract::{Multipart, Path, Query, State},
    http::StatusCode,
    Json,
};

use crate::api::dto::{
    ListVideosQuery, PaginatedResponse, StatsResponse, UpdateVideoRequest, VideoResponse,
};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// POST /api/videos - Upload a new video
pub async fn upload_video(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> AppResult<(StatusCode, Json<VideoResponse>)> {
    let mut file_data: Option<Vec<u8>> = None;
    let mut filename: Option<String> = None;
    let mut title: Option<String> = None;
    let mut description: Option<String> = None;
    let mut tags: Option<Vec<String>> = None;

    // Parse multipart form
    while let Some(field) = multipart.next_field().await.map_err(|e| {
        AppError::BadRequest(format!("Failed to read multipart field: {}", e))
    })? {
        let field_name = field.name().unwrap_or_default().to_string();

        match field_name.as_str() {
            "file" => {
                filename = field.file_name().map(|s| s.to_string());
                file_data = Some(field.bytes().await.map_err(|e| {
                    AppError::BadRequest(format!("Failed to read file data: {}", e))
                })?.to_vec());
            }
            "title" => {
                title = Some(field.text().await.map_err(|e| {
                    AppError::BadRequest(format!("Failed to read title: {}", e))
                })?);
            }
            "description" => {
                let text = field.text().await.map_err(|e| {
                    AppError::BadRequest(format!("Failed to read description: {}", e))
                })?;
                if !text.is_empty() {
                    description = Some(text);
                }
            }
            "tags" => {
                let text = field.text().await.map_err(|e| {
                    AppError::BadRequest(format!("Failed to read tags: {}", e))
                })?;
                if !text.is_empty() {
                    // Parse tags as JSON array or comma-separated string
                    tags = if text.starts_with('[') {
                        serde_json::from_str(&text).ok()
                    } else {
                        Some(text.split(',').map(|s| s.trim().to_string()).collect())
                    };
                }
            }
            _ => {
                // Ignore unknown fields
            }
        }
    }

    // Validate required fields
    let file_data = file_data.ok_or_else(|| AppError::BadRequest("File is required".to_string()))?;
    let filename = filename.unwrap_or_else(|| "video.mp4".to_string());
    let title = title.ok_or_else(|| AppError::BadRequest("Title is required".to_string()))?;

    if title.trim().is_empty() {
        return Err(AppError::Validation("Title cannot be empty".to_string()));
    }

    if file_data.is_empty() {
        return Err(AppError::BadRequest("File is empty".to_string()));
    }

    // Check file size
    let max_size = state.config.upload.max_file_size;
    if file_data.len() as u64 > max_size {
        return Err(AppError::FileTooLarge);
    }

    // Check file extension
    let ext = filename.rsplit('.').next().unwrap_or("").to_lowercase();
    if !state.config.upload.allowed_extensions.contains(&ext) {
        return Err(AppError::UnsupportedMediaType(format!(
            "File extension '{}' is not allowed",
            ext
        )));
    }

    // Create video
    let video = state
        .video_service
        .create_video(file_data, &filename, title, description, tags)
        .await?;

    Ok((StatusCode::CREATED, Json(VideoResponse::from(video))))
}

/// GET /api/videos - List videos with pagination
pub async fn list_videos(
    State(state): State<AppState>,
    Query(query): Query<ListVideosQuery>,
) -> AppResult<Json<PaginatedResponse<VideoResponse>>> {
    // Validate and normalize pagination parameters
    let (page, limit) = query.validated_pagination();
    let tag = query.normalized_tag();

    let (videos, total) = state
        .video_service
        .list_videos_filtered(
            page,
            limit,
            query.sort,
            query.order,
            tag.as_deref(),
            query.status,
        )
        .await?;

    let responses: Vec<VideoResponse> = videos.into_iter().map(Into::into).collect();

    Ok(Json(PaginatedResponse::new(responses, total, page, limit)))
}

/// GET /api/videos/:id - Get single video
pub async fn get_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<VideoResponse>> {
    let video = state
        .video_service
        .get_video(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Video {} not found", id)))?;

    Ok(Json(VideoResponse::from(video)))
}

/// PATCH /api/videos/:id - Update video metadata
pub async fn update_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<UpdateVideoRequest>,
) -> AppResult<Json<VideoResponse>> {
    let video = state
        .video_service
        .update_video(&id, request.title, request.description, request.tags)
        .await?;

    Ok(Json(VideoResponse::from(video)))
}

/// DELETE /api/videos/:id - Delete video
pub async fn delete_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    state.video_service.delete_video(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /api/stats - Get library statistics
pub async fn get_stats(State(state): State<AppState>) -> AppResult<Json<StatsResponse>> {
    let stats = state.video_service.get_stats().await?;
    Ok(Json(StatsResponse::from(stats)))
}
