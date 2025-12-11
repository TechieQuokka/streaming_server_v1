//! Search and tag handlers.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};

use crate::api::dto::{
    BulkTagRequest, BulkTagResponse, ListTagsQuery, RenameTagRequest, SearchQuery, TagResponse,
    TagsResponse, VideoResponse,
};
use crate::api::validation::normalize_tag;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// GET /api/search - Full-text search with sanitized input
pub async fn search_videos(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> AppResult<Json<Vec<VideoResponse>>> {
    // Validate search limit
    let limit = query.validated_limit();

    // Search is automatically sanitized in the service layer
    let videos = state.video_service.search(&query.q, limit).await?;

    let responses: Vec<VideoResponse> = videos.into_iter().map(Into::into).collect();

    Ok(Json(responses))
}

/// GET /api/tags - List all tags with optional filtering
pub async fn list_tags(
    State(state): State<AppState>,
    Query(query): Query<ListTagsQuery>,
) -> AppResult<Json<TagsResponse>> {
    let tags = state
        .video_service
        .list_tags_filtered(query.prefix.as_deref(), query.min_count, query.limit)
        .await?;

    let total = state.video_service.count_tags().await?;

    Ok(Json(TagsResponse { tags, total }))
}

/// GET /api/tags/:name - Get a single tag by name
pub async fn get_tag(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> AppResult<Json<TagResponse>> {
    let normalized_name = normalize_tag(&name)
        .ok_or_else(|| AppError::BadRequest("Invalid tag name".to_string()))?;

    let tag = state
        .video_service
        .get_tag(&normalized_name)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Tag '{}' not found", normalized_name)))?;

    Ok(Json(TagResponse::from(tag)))
}

/// PUT /api/tags - Rename a tag
pub async fn rename_tag(
    State(state): State<AppState>,
    Json(request): Json<RenameTagRequest>,
) -> AppResult<Json<serde_json::Value>> {
    let (old_name, new_name) = request
        .validate()
        .map_err(|e| AppError::BadRequest(e.to_string()))?;

    let affected = state.video_service.rename_tag(&old_name, &new_name).await?;

    Ok(Json(serde_json::json!({
        "old_name": old_name,
        "new_name": new_name,
        "affected_videos": affected
    })))
}

/// DELETE /api/tags/:name - Delete a tag from all videos
pub async fn delete_tag(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> AppResult<StatusCode> {
    let normalized_name = normalize_tag(&name)
        .ok_or_else(|| AppError::BadRequest("Invalid tag name".to_string()))?;

    state.video_service.delete_tag(&normalized_name).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/tags/bulk/add - Add tags to multiple videos
pub async fn bulk_add_tags(
    State(state): State<AppState>,
    Json(request): Json<BulkTagRequest>,
) -> AppResult<Json<BulkTagResponse>> {
    let validated = request
        .validate()
        .map_err(|e| AppError::BadRequest(e.to_string()))?;

    let affected = state
        .video_service
        .add_tags_to_videos(&validated.video_ids, &validated.tags)
        .await?;

    Ok(Json(BulkTagResponse {
        affected_videos: affected,
        tags: validated.tags,
    }))
}

/// POST /api/tags/bulk/remove - Remove tags from multiple videos
pub async fn bulk_remove_tags(
    State(state): State<AppState>,
    Json(request): Json<BulkTagRequest>,
) -> AppResult<Json<BulkTagResponse>> {
    let validated = request
        .validate()
        .map_err(|e| AppError::BadRequest(e.to_string()))?;

    let affected = state
        .video_service
        .remove_tags_from_videos(&validated.video_ids, &validated.tags)
        .await?;

    Ok(Json(BulkTagResponse {
        affected_videos: affected,
        tags: validated.tags,
    }))
}
