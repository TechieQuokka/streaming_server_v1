//! Video service - Business logic for video operations.

use std::sync::Arc;

use chrono::Utc;
use ulid::Ulid;

use crate::config::AppConfig;
use crate::error::{ServiceError, ServiceResult};
use crate::models::{LibraryStats, SortField, SortOrder, Tag, Video, VideoStatus};
use crate::services::{FFprobeService, ThumbnailService};
use crate::storage::{LocalStorage, SqliteVideoRepository};

/// Video service for managing video operations.
pub struct VideoService {
    repository: Arc<SqliteVideoRepository>,
    storage: Arc<LocalStorage>,
    metadata_service: Arc<FFprobeService>,
    thumbnail_service: Arc<ThumbnailService>,
}

impl VideoService {
    /// Create a new video service.
    pub fn new(
        repository: Arc<SqliteVideoRepository>,
        storage: Arc<LocalStorage>,
        metadata_service: Arc<FFprobeService>,
        thumbnail_service: Arc<ThumbnailService>,
    ) -> Self {
        Self {
            repository,
            storage,
            metadata_service,
            thumbnail_service,
        }
    }

    /// Create from application config and dependencies.
    pub fn from_config(
        config: &AppConfig,
        repository: Arc<SqliteVideoRepository>,
        storage: Arc<LocalStorage>,
    ) -> Self {
        let metadata_service = Arc::new(FFprobeService::new(&config.ffmpeg.ffprobe_path));
        let thumbnail_service = Arc::new(ThumbnailService::new(
            &config.ffmpeg.ffmpeg_path,
            &config.ffmpeg.thumbnail_time,
            config.ffmpeg.thumbnail_width,
        ));

        Self::new(repository, storage, metadata_service, thumbnail_service)
    }

    /// Upload and create a new video.
    ///
    /// This method:
    /// 1. Generates a unique ID
    /// 2. Stores the file
    /// 3. Creates the database record
    /// 4. Spawns background tasks for metadata extraction and thumbnail generation
    pub async fn create_video(
        &self,
        file_data: Vec<u8>,
        filename: &str,
        title: String,
        description: Option<String>,
        tags: Option<Vec<String>>,
    ) -> ServiceResult<Video> {
        // 1. Generate unique ID
        let id = Ulid::new().to_string();
        tracing::info!(video_id = %id, filename = %filename, "Creating new video");

        // 2. Store the file
        let file_path = self
            .storage
            .store_video(&id, &file_data)
            .await
            .map_err(|e| ServiceError::Storage(e.to_string()))?;

        let file_size = file_data.len() as u64;

        // 3. Detect MIME type
        let mime_type = mime_guess::from_path(filename)
            .first()
            .map(|m| m.to_string())
            .unwrap_or_else(|| "video/mp4".to_string());

        // 4. Create initial video record
        let now = Utc::now();
        let video = Video {
            id: id.clone(),
            title,
            description,
            tags: tags.unwrap_or_default(),
            file_path: file_path.clone(),
            file_size,
            mime_type,
            duration_seconds: None,
            width: None,
            height: None,
            codec: None,
            bitrate: None,
            status: VideoStatus::Processing,
            thumbnail_path: None,
            created_at: now,
            updated_at: now,
        };

        self.repository
            .create(&video)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        // 5. Spawn background processing
        self.spawn_background_processing(id.clone(), file_path);

        tracing::info!(video_id = %id, "Video created, processing started");
        Ok(video)
    }

    /// Spawn background tasks for metadata extraction and thumbnail generation.
    fn spawn_background_processing(&self, video_id: String, file_path: String) {
        let repository = self.repository.clone();
        let storage = self.storage.clone();
        let metadata_service = self.metadata_service.clone();
        let thumbnail_service = self.thumbnail_service.clone();

        tokio::spawn(async move {
            let full_path = storage.full_path(&file_path);
            let full_path_str = full_path.to_string_lossy();

            // Extract metadata
            match metadata_service.extract_metadata(&full_path_str).await {
                Ok(metadata) => {
                    if let Err(e) = repository
                        .update_metadata(
                            &video_id,
                            metadata.duration,
                            metadata.width,
                            metadata.height,
                            metadata.codec.as_deref(),
                            metadata.bitrate,
                            &metadata.mime_type,
                        )
                        .await
                    {
                        tracing::error!(
                            video_id = %video_id,
                            error = %e,
                            "Failed to update metadata"
                        );
                    }
                }
                Err(e) => {
                    tracing::error!(
                        video_id = %video_id,
                        error = %e,
                        "Failed to extract metadata"
                    );
                }
            }

            // Generate thumbnail
            let thumbnail_output = storage
                .full_path(&format!("thumbnails/{}.jpg", video_id));
            let thumbnail_output_str = thumbnail_output.to_string_lossy();

            match thumbnail_service
                .generate(&full_path_str, &thumbnail_output_str)
                .await
            {
                Ok(_) => {
                    let relative_path = format!("thumbnails/{}.jpg", video_id);
                    if let Err(e) = repository
                        .update_thumbnail(&video_id, Some(&relative_path))
                        .await
                    {
                        tracing::error!(
                            video_id = %video_id,
                            error = %e,
                            "Failed to update thumbnail path"
                        );
                    }
                }
                Err(e) => {
                    tracing::warn!(
                        video_id = %video_id,
                        error = %e,
                        "Failed to generate thumbnail"
                    );
                }
            }

            // Mark as ready
            if let Err(e) = repository
                .update_status(&video_id, VideoStatus::Ready)
                .await
            {
                tracing::error!(
                    video_id = %video_id,
                    error = %e,
                    "Failed to update status to Ready"
                );
            }

            tracing::info!(video_id = %video_id, "Background processing completed");
        });
    }

    /// Get a video by ID.
    pub async fn get_video(&self, id: &str) -> ServiceResult<Option<Video>> {
        self.repository
            .find_by_id(id)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// List videos with pagination and filtering.
    pub async fn list_videos(
        &self,
        page: u32,
        limit: u32,
        sort: SortField,
        order: SortOrder,
        tag: Option<&str>,
    ) -> ServiceResult<(Vec<Video>, u64)> {
        self.list_videos_filtered(page, limit, sort, order, tag, None).await
    }

    /// List videos with pagination and advanced filtering.
    pub async fn list_videos_filtered(
        &self,
        page: u32,
        limit: u32,
        sort: SortField,
        order: SortOrder,
        tag: Option<&str>,
        status: Option<VideoStatus>,
    ) -> ServiceResult<(Vec<Video>, u64)> {
        let offset = page.saturating_sub(1) * limit;

        let videos = self
            .repository
            .find_all_filtered(offset, limit, sort, order, tag, status)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        let total = self
            .repository
            .count_filtered(tag, status)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        Ok((videos, total))
    }

    /// Update video metadata.
    pub async fn update_video(
        &self,
        id: &str,
        title: Option<String>,
        description: Option<String>,
        tags: Option<Vec<String>>,
    ) -> ServiceResult<Video> {
        // Get existing video
        let existing = self
            .repository
            .find_by_id(id)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?
            .ok_or_else(|| ServiceError::VideoNotFound(id.to_string()))?;

        // Build updated video
        let updated = Video {
            title: title.unwrap_or(existing.title),
            description: description.or(existing.description),
            tags: tags.unwrap_or(existing.tags),
            updated_at: Utc::now(),
            ..existing
        };

        self.repository
            .update(&updated)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        tracing::info!(video_id = %id, "Video updated");
        Ok(updated)
    }

    /// Delete a video and its associated files.
    pub async fn delete_video(&self, id: &str) -> ServiceResult<()> {
        // Get video to find file paths
        let video = self
            .repository
            .find_by_id(id)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?
            .ok_or_else(|| ServiceError::VideoNotFound(id.to_string()))?;

        // Delete from database first
        self.repository
            .delete(id)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        // Delete video file (ignore errors)
        if let Err(e) = self.storage.delete(&video.file_path).await {
            tracing::warn!(
                video_id = %id,
                error = %e,
                "Failed to delete video file"
            );
        }

        // Delete thumbnail if exists
        if let Some(thumb_path) = video.thumbnail_path {
            if let Err(e) = self.storage.delete(&thumb_path).await {
                tracing::warn!(
                    video_id = %id,
                    error = %e,
                    "Failed to delete thumbnail"
                );
            }
        }

        tracing::info!(video_id = %id, "Video deleted");
        Ok(())
    }

    /// Get file path for streaming.
    pub async fn get_video_file_path(&self, id: &str) -> ServiceResult<Option<String>> {
        let video = self
            .repository
            .find_by_id(id)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        Ok(video.map(|v| {
            self.storage
                .full_path(&v.file_path)
                .to_string_lossy()
                .to_string()
        }))
    }

    /// Get thumbnail file path.
    pub async fn get_thumbnail_path(&self, id: &str) -> ServiceResult<Option<String>> {
        let video = self
            .repository
            .find_by_id(id)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        Ok(video.and_then(|v| {
            v.thumbnail_path.map(|p| {
                self.storage.full_path(&p).to_string_lossy().to_string()
            })
        }))
    }

    /// Generate thumbnail on-demand for a video that doesn't have one yet.
    ///
    /// This is useful for videos where background processing failed or
    /// for generating thumbnails lazily on first request.
    ///
    /// Returns the full path to the generated thumbnail, or None if the video doesn't exist.
    pub async fn generate_thumbnail_on_demand(&self, id: &str) -> ServiceResult<Option<String>> {
        // Get video to check it exists
        let video = self
            .repository
            .find_by_id(id)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        let video = match video {
            Some(v) => v,
            None => return Ok(None),
        };

        // If thumbnail already exists, return it
        if let Some(ref thumb_path) = video.thumbnail_path {
            let full_path = self.storage.full_path(thumb_path);
            if full_path.exists() {
                return Ok(Some(full_path.to_string_lossy().to_string()));
            }
        }

        // Generate new thumbnail
        let video_full_path = self.storage.full_path(&video.file_path);
        let video_path_str = video_full_path.to_string_lossy();

        let thumbnail_output = self.storage.full_path(&format!("thumbnails/{}.jpg", id));
        let thumbnail_output_str = thumbnail_output.to_string_lossy();

        self.thumbnail_service
            .generate(&video_path_str, &thumbnail_output_str)
            .await?;

        // Update database with thumbnail path
        let relative_path = format!("thumbnails/{}.jpg", id);
        self.repository
            .update_thumbnail(id, Some(&relative_path))
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        tracing::info!(video_id = %id, "Thumbnail generated on-demand");
        Ok(Some(thumbnail_output.to_string_lossy().to_string()))
    }

    /// Force regenerate thumbnail for a video.
    ///
    /// Deletes any existing thumbnail and generates a new one.
    /// Returns the full path to the new thumbnail.
    pub async fn regenerate_thumbnail(&self, id: &str) -> ServiceResult<Option<String>> {
        // Get video to check it exists
        let video = self
            .repository
            .find_by_id(id)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        let video = match video {
            Some(v) => v,
            None => return Ok(None),
        };

        // Delete existing thumbnail if it exists
        if let Some(ref thumb_path) = video.thumbnail_path {
            let full_path = self.storage.full_path(thumb_path);
            if full_path.exists() {
                if let Err(e) = tokio::fs::remove_file(&full_path).await {
                    tracing::warn!(
                        video_id = %id,
                        error = %e,
                        "Failed to delete existing thumbnail"
                    );
                }
            }
        }

        // Generate new thumbnail
        let video_full_path = self.storage.full_path(&video.file_path);
        let video_path_str = video_full_path.to_string_lossy();

        let thumbnail_output = self.storage.full_path(&format!("thumbnails/{}.jpg", id));
        let thumbnail_output_str = thumbnail_output.to_string_lossy();

        self.thumbnail_service
            .generate(&video_path_str, &thumbnail_output_str)
            .await?;

        // Update database with thumbnail path
        let relative_path = format!("thumbnails/{}.jpg", id);
        self.repository
            .update_thumbnail(id, Some(&relative_path))
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))?;

        tracing::info!(video_id = %id, "Thumbnail regenerated");
        Ok(Some(thumbnail_output.to_string_lossy().to_string()))
    }

    /// Search videos by text query with sanitized input.
    ///
    /// The query is sanitized for FTS5 safety and falls back to LIKE search if FTS5 fails.
    pub async fn search(&self, query: &str, limit: u32) -> ServiceResult<Vec<Video>> {
        use crate::api::validation::sanitize_fts5_query;

        let sanitized_query = sanitize_fts5_query(query);

        if sanitized_query.is_empty() {
            return Ok(Vec::new());
        }

        self.repository
            .search_with_fallback(&sanitized_query, limit)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// List all tags.
    pub async fn list_tags(&self) -> ServiceResult<Vec<Tag>> {
        self.repository
            .list_tags()
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// List tags with filtering options.
    pub async fn list_tags_filtered(
        &self,
        prefix: Option<&str>,
        min_count: u64,
        limit: u32,
    ) -> ServiceResult<Vec<Tag>> {
        self.repository
            .list_tags_filtered(prefix, min_count, limit)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// Get total count of unique tags.
    pub async fn count_tags(&self) -> ServiceResult<u64> {
        self.repository
            .count_tags()
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// Get a single tag by name.
    pub async fn get_tag(&self, name: &str) -> ServiceResult<Option<Tag>> {
        self.repository
            .get_tag(name)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// Rename a tag across all videos.
    pub async fn rename_tag(&self, old_name: &str, new_name: &str) -> ServiceResult<u64> {
        self.repository
            .rename_tag(old_name, new_name)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// Delete a tag from all videos.
    pub async fn delete_tag(&self, tag_name: &str) -> ServiceResult<u64> {
        self.repository
            .delete_tag(tag_name)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// Add tags to multiple videos.
    pub async fn add_tags_to_videos(
        &self,
        video_ids: &[String],
        tags: &[String],
    ) -> ServiceResult<u64> {
        self.repository
            .add_tags_to_videos(video_ids, tags)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// Remove tags from multiple videos.
    pub async fn remove_tags_from_videos(
        &self,
        video_ids: &[String],
        tags: &[String],
    ) -> ServiceResult<u64> {
        self.repository
            .remove_tags_from_videos(video_ids, tags)
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }

    /// Get library statistics.
    pub async fn get_stats(&self) -> ServiceResult<LibraryStats> {
        self.repository
            .get_stats()
            .await
            .map_err(|e| ServiceError::Repository(e.to_string()))
    }
}
