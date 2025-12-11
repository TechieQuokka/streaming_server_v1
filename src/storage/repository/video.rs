//! SQLite video repository implementation.

use chrono::{DateTime, Utc};
use sqlx::{Row, SqlitePool};

use crate::error::{RepoResult, RepositoryError};
use crate::models::{LibraryStats, SortField, SortOrder, Tag, Video, VideoStatus};

/// SQLite-based video repository.
pub struct SqliteVideoRepository {
    pool: SqlitePool,
}

impl SqliteVideoRepository {
    /// Create a new repository instance.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Create a new video record.
    pub async fn create(&self, video: &Video) -> RepoResult<()> {
        let mut tx = self.pool.begin().await?;

        // Insert video
        sqlx::query(
            r#"
            INSERT INTO videos (
                id, title, description, file_path, file_size, mime_type,
                duration_seconds, width, height, codec, bitrate,
                status, thumbnail_path, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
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

        tx.commit().await?;

        tracing::debug!(video_id = %video.id, "Created video record");
        Ok(())
    }

    /// Find a video by ID.
    pub async fn find_by_id(&self, id: &str) -> RepoResult<Option<Video>> {
        let row = sqlx::query(
            r#"
            SELECT v.*, GROUP_CONCAT(t.tag) as tags
            FROM videos v
            LEFT JOIN video_tags t ON v.id = t.video_id
            WHERE v.id = ?
            GROUP BY v.id
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| video_from_row(&r)))
    }

    /// Find all videos with pagination and optional filtering.
    pub async fn find_all(
        &self,
        offset: u32,
        limit: u32,
        sort: SortField,
        order: SortOrder,
        tag: Option<&str>,
    ) -> RepoResult<Vec<Video>> {
        self.find_all_filtered(offset, limit, sort, order, tag, None).await
    }

    /// Find all videos with pagination and advanced filtering.
    pub async fn find_all_filtered(
        &self,
        offset: u32,
        limit: u32,
        sort: SortField,
        order: SortOrder,
        tag: Option<&str>,
        status: Option<VideoStatus>,
    ) -> RepoResult<Vec<Video>> {
        let sort_field = sort.as_sql();
        let sort_order = order.as_sql();

        // Build query based on filters
        let rows = match (tag, status) {
            (Some(tag), Some(status)) => {
                let query = format!(
                    r#"
                    SELECT v.*, GROUP_CONCAT(t2.tag) as tags
                    FROM videos v
                    JOIN video_tags t ON v.id = t.video_id AND t.tag = ?
                    LEFT JOIN video_tags t2 ON v.id = t2.video_id
                    WHERE v.status = ?
                    GROUP BY v.id
                    ORDER BY v.{} {}
                    LIMIT ? OFFSET ?
                    "#,
                    sort_field, sort_order
                );
                sqlx::query(&query)
                    .bind(tag)
                    .bind(status.as_str())
                    .bind(limit as i32)
                    .bind(offset as i32)
                    .fetch_all(&self.pool)
                    .await?
            }
            (Some(tag), None) => {
                let query = format!(
                    r#"
                    SELECT v.*, GROUP_CONCAT(t2.tag) as tags
                    FROM videos v
                    JOIN video_tags t ON v.id = t.video_id AND t.tag = ?
                    LEFT JOIN video_tags t2 ON v.id = t2.video_id
                    GROUP BY v.id
                    ORDER BY v.{} {}
                    LIMIT ? OFFSET ?
                    "#,
                    sort_field, sort_order
                );
                sqlx::query(&query)
                    .bind(tag)
                    .bind(limit as i32)
                    .bind(offset as i32)
                    .fetch_all(&self.pool)
                    .await?
            }
            (None, Some(status)) => {
                let query = format!(
                    r#"
                    SELECT v.*, GROUP_CONCAT(t.tag) as tags
                    FROM videos v
                    LEFT JOIN video_tags t ON v.id = t.video_id
                    WHERE v.status = ?
                    GROUP BY v.id
                    ORDER BY v.{} {}
                    LIMIT ? OFFSET ?
                    "#,
                    sort_field, sort_order
                );
                sqlx::query(&query)
                    .bind(status.as_str())
                    .bind(limit as i32)
                    .bind(offset as i32)
                    .fetch_all(&self.pool)
                    .await?
            }
            (None, None) => {
                let query = format!(
                    r#"
                    SELECT v.*, GROUP_CONCAT(t.tag) as tags
                    FROM videos v
                    LEFT JOIN video_tags t ON v.id = t.video_id
                    GROUP BY v.id
                    ORDER BY v.{} {}
                    LIMIT ? OFFSET ?
                    "#,
                    sort_field, sort_order
                );
                sqlx::query(&query)
                    .bind(limit as i32)
                    .bind(offset as i32)
                    .fetch_all(&self.pool)
                    .await?
            }
        };

        Ok(rows.iter().map(video_from_row).collect())
    }

    /// Count videos, optionally filtered by tag.
    pub async fn count(&self, tag: Option<&str>) -> RepoResult<u64> {
        self.count_filtered(tag, None).await
    }

    /// Count videos with advanced filtering.
    pub async fn count_filtered(
        &self,
        tag: Option<&str>,
        status: Option<VideoStatus>,
    ) -> RepoResult<u64> {
        let count: (i64,) = match (tag, status) {
            (Some(tag), Some(status)) => {
                sqlx::query_as(
                    r#"
                    SELECT COUNT(DISTINCT v.id)
                    FROM videos v
                    JOIN video_tags t ON v.id = t.video_id
                    WHERE t.tag = ? AND v.status = ?
                    "#,
                )
                .bind(tag)
                .bind(status.as_str())
                .fetch_one(&self.pool)
                .await?
            }
            (Some(tag), None) => {
                sqlx::query_as("SELECT COUNT(DISTINCT video_id) FROM video_tags WHERE tag = ?")
                    .bind(tag)
                    .fetch_one(&self.pool)
                    .await?
            }
            (None, Some(status)) => {
                sqlx::query_as("SELECT COUNT(*) FROM videos WHERE status = ?")
                    .bind(status.as_str())
                    .fetch_one(&self.pool)
                    .await?
            }
            (None, None) => {
                sqlx::query_as("SELECT COUNT(*) FROM videos")
                    .fetch_one(&self.pool)
                    .await?
            }
        };

        Ok(count.0 as u64)
    }

    /// Update a video's metadata.
    pub async fn update(&self, video: &Video) -> RepoResult<()> {
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            r#"
            UPDATE videos SET
                title = ?, description = ?, updated_at = ?
            WHERE id = ?
            "#,
        )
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

        tx.commit().await?;

        tracing::debug!(video_id = %video.id, "Updated video record");
        Ok(())
    }

    /// Delete a video by ID.
    pub async fn delete(&self, id: &str) -> RepoResult<()> {
        // Tags are deleted via CASCADE
        let result = sqlx::query("DELETE FROM videos WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(RepositoryError::NotFound);
        }

        tracing::debug!(video_id = %id, "Deleted video record");
        Ok(())
    }

    /// Update video status.
    pub async fn update_status(&self, id: &str, status: VideoStatus) -> RepoResult<()> {
        sqlx::query("UPDATE videos SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(Utc::now().to_rfc3339())
            .bind(id)
            .execute(&self.pool)
            .await?;

        tracing::debug!(video_id = %id, status = ?status, "Updated video status");
        Ok(())
    }

    /// Update video thumbnail path.
    pub async fn update_thumbnail(&self, id: &str, path: Option<&str>) -> RepoResult<()> {
        sqlx::query("UPDATE videos SET thumbnail_path = ?, updated_at = ? WHERE id = ?")
            .bind(path)
            .bind(Utc::now().to_rfc3339())
            .bind(id)
            .execute(&self.pool)
            .await?;

        tracing::debug!(video_id = %id, "Updated thumbnail path");
        Ok(())
    }

    /// Update video metadata after FFprobe extraction.
    pub async fn update_metadata(
        &self,
        id: &str,
        duration: Option<f64>,
        width: Option<u32>,
        height: Option<u32>,
        codec: Option<&str>,
        bitrate: Option<u64>,
        mime_type: &str,
    ) -> RepoResult<()> {
        sqlx::query(
            r#"
            UPDATE videos SET
                duration_seconds = ?,
                width = ?,
                height = ?,
                codec = ?,
                bitrate = ?,
                mime_type = ?,
                updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(duration)
        .bind(width.map(|w| w as i32))
        .bind(height.map(|h| h as i32))
        .bind(codec)
        .bind(bitrate.map(|b| b as i64))
        .bind(mime_type)
        .bind(Utc::now().to_rfc3339())
        .bind(id)
        .execute(&self.pool)
        .await?;

        tracing::debug!(video_id = %id, "Updated video metadata");
        Ok(())
    }

    /// Search videos by title and description using FTS5.
    ///
    /// The query should be pre-sanitized using `sanitize_fts5_query`.
    /// Empty queries will return an empty result set.
    pub async fn search(&self, query: &str, limit: u32) -> RepoResult<Vec<Video>> {
        // Return empty results for empty queries
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }

        let rows = sqlx::query(
            r#"
            SELECT v.*, GROUP_CONCAT(t.tag) as tags
            FROM videos v
            JOIN videos_fts fts ON v.rowid = fts.rowid
            LEFT JOIN video_tags t ON v.id = t.video_id
            WHERE videos_fts MATCH ?
            GROUP BY v.id
            ORDER BY rank
            LIMIT ?
            "#,
        )
        .bind(query)
        .bind(limit as i32)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(video_from_row).collect())
    }

    /// Search videos with a fallback to LIKE-based search if FTS5 fails.
    ///
    /// This provides more robust search that handles edge cases where FTS5
    /// might fail due to syntax issues.
    pub async fn search_with_fallback(&self, query: &str, limit: u32) -> RepoResult<Vec<Video>> {
        // First try FTS5 search
        match self.search(query, limit).await {
            Ok(results) => Ok(results),
            Err(_) => {
                // Fallback to LIKE-based search
                self.search_like(query, limit).await
            }
        }
    }

    /// Simple LIKE-based search as a fallback.
    pub async fn search_like(&self, query: &str, limit: u32) -> RepoResult<Vec<Video>> {
        let pattern = format!("%{}%", query.trim());

        let rows = sqlx::query(
            r#"
            SELECT v.*, GROUP_CONCAT(t.tag) as tags
            FROM videos v
            LEFT JOIN video_tags t ON v.id = t.video_id
            WHERE v.title LIKE ? OR v.description LIKE ?
            GROUP BY v.id
            ORDER BY v.created_at DESC
            LIMIT ?
            "#,
        )
        .bind(&pattern)
        .bind(&pattern)
        .bind(limit as i32)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(video_from_row).collect())
    }

    /// List all tags with their usage counts.
    pub async fn list_tags(&self) -> RepoResult<Vec<Tag>> {
        let rows: Vec<(String, i64)> = sqlx::query_as(
            r#"
            SELECT tag, COUNT(*) as count
            FROM video_tags
            GROUP BY tag
            ORDER BY count DESC, tag ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|(name, count)| Tag {
                name,
                count: count as u64,
            })
            .collect())
    }

    /// List tags with optional filtering.
    pub async fn list_tags_filtered(
        &self,
        prefix: Option<&str>,
        min_count: u64,
        limit: u32,
    ) -> RepoResult<Vec<Tag>> {
        let rows: Vec<(String, i64)> = if let Some(prefix) = prefix {
            let pattern = format!("{}%", prefix.to_lowercase());
            sqlx::query_as(
                r#"
                SELECT tag, COUNT(*) as count
                FROM video_tags
                WHERE LOWER(tag) LIKE ?
                GROUP BY tag
                HAVING count >= ?
                ORDER BY count DESC, tag ASC
                LIMIT ?
                "#,
            )
            .bind(&pattern)
            .bind(min_count as i64)
            .bind(limit as i32)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as(
                r#"
                SELECT tag, COUNT(*) as count
                FROM video_tags
                GROUP BY tag
                HAVING count >= ?
                ORDER BY count DESC, tag ASC
                LIMIT ?
                "#,
            )
            .bind(min_count as i64)
            .bind(limit as i32)
            .fetch_all(&self.pool)
            .await?
        };

        Ok(rows
            .into_iter()
            .map(|(name, count)| Tag {
                name,
                count: count as u64,
            })
            .collect())
    }

    /// Get total count of unique tags.
    pub async fn count_tags(&self) -> RepoResult<u64> {
        let (count,): (i64,) = sqlx::query_as("SELECT COUNT(DISTINCT tag) FROM video_tags")
            .fetch_one(&self.pool)
            .await?;
        Ok(count as u64)
    }

    /// Rename a tag across all videos.
    pub async fn rename_tag(&self, old_name: &str, new_name: &str) -> RepoResult<u64> {
        // Check if new tag already exists for any video that has the old tag
        // If so, we need to handle potential duplicates

        let mut tx = self.pool.begin().await?;

        // Get all video IDs that have the old tag
        let video_ids: Vec<(String,)> = sqlx::query_as(
            "SELECT video_id FROM video_tags WHERE tag = ?",
        )
        .bind(old_name)
        .fetch_all(&mut *tx)
        .await?;

        if video_ids.is_empty() {
            tx.rollback().await?;
            return Err(RepositoryError::NotFound);
        }

        let affected = video_ids.len() as u64;

        // For each video, check if new tag already exists
        for (video_id,) in &video_ids {
            let exists: Option<(i64,)> = sqlx::query_as(
                "SELECT 1 FROM video_tags WHERE video_id = ? AND tag = ?",
            )
            .bind(video_id)
            .bind(new_name)
            .fetch_optional(&mut *tx)
            .await?;

            if exists.is_some() {
                // New tag already exists, just delete the old one
                sqlx::query("DELETE FROM video_tags WHERE video_id = ? AND tag = ?")
                    .bind(video_id)
                    .bind(old_name)
                    .execute(&mut *tx)
                    .await?;
            } else {
                // Update old tag to new tag
                sqlx::query("UPDATE video_tags SET tag = ? WHERE video_id = ? AND tag = ?")
                    .bind(new_name)
                    .bind(video_id)
                    .bind(old_name)
                    .execute(&mut *tx)
                    .await?;
            }
        }

        tx.commit().await?;

        tracing::info!(old_tag = %old_name, new_tag = %new_name, affected = affected, "Renamed tag");
        Ok(affected)
    }

    /// Delete a tag from all videos.
    pub async fn delete_tag(&self, tag_name: &str) -> RepoResult<u64> {
        let result = sqlx::query("DELETE FROM video_tags WHERE tag = ?")
            .bind(tag_name)
            .execute(&self.pool)
            .await?;

        let affected = result.rows_affected();

        if affected == 0 {
            return Err(RepositoryError::NotFound);
        }

        tracing::info!(tag = %tag_name, affected = affected, "Deleted tag");
        Ok(affected)
    }

    /// Add tags to multiple videos.
    pub async fn add_tags_to_videos(
        &self,
        video_ids: &[String],
        tags: &[String],
    ) -> RepoResult<u64> {
        let mut tx = self.pool.begin().await?;
        let mut affected = 0u64;

        for video_id in video_ids {
            for tag in tags {
                // Use INSERT OR IGNORE to handle duplicates gracefully
                let result = sqlx::query(
                    "INSERT OR IGNORE INTO video_tags (video_id, tag) VALUES (?, ?)",
                )
                .bind(video_id)
                .bind(tag)
                .execute(&mut *tx)
                .await?;

                affected += result.rows_affected();
            }
        }

        tx.commit().await?;

        tracing::info!(videos = video_ids.len(), tags = tags.len(), affected = affected, "Added tags to videos");
        Ok(affected)
    }

    /// Remove tags from multiple videos.
    pub async fn remove_tags_from_videos(
        &self,
        video_ids: &[String],
        tags: &[String],
    ) -> RepoResult<u64> {
        let mut tx = self.pool.begin().await?;
        let mut affected = 0u64;

        for video_id in video_ids {
            for tag in tags {
                let result = sqlx::query(
                    "DELETE FROM video_tags WHERE video_id = ? AND tag = ?",
                )
                .bind(video_id)
                .bind(tag)
                .execute(&mut *tx)
                .await?;

                affected += result.rows_affected();
            }
        }

        tx.commit().await?;

        tracing::info!(videos = video_ids.len(), tags = tags.len(), affected = affected, "Removed tags from videos");
        Ok(affected)
    }

    /// Get a single tag by name with its count.
    pub async fn get_tag(&self, name: &str) -> RepoResult<Option<Tag>> {
        let row: Option<(String, i64)> = sqlx::query_as(
            r#"
            SELECT tag, COUNT(*) as count
            FROM video_tags
            WHERE tag = ?
            GROUP BY tag
            "#,
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|(name, count)| Tag {
            name,
            count: count as u64,
        }))
    }

    /// Get library statistics.
    pub async fn get_stats(&self) -> RepoResult<LibraryStats> {
        let (total_videos, total_size, total_duration): (i64, Option<i64>, Option<f64>) =
            sqlx::query_as(
                r#"
            SELECT
                COUNT(*) as total_videos,
                SUM(file_size) as total_size,
                SUM(duration_seconds) as total_duration
            FROM videos
            "#,
            )
            .fetch_one(&self.pool)
            .await?;

        let (total_tags,): (i64,) = sqlx::query_as("SELECT COUNT(DISTINCT tag) FROM video_tags")
            .fetch_one(&self.pool)
            .await?;

        Ok(LibraryStats {
            total_videos: total_videos as u64,
            total_size_bytes: total_size.unwrap_or(0) as u64,
            total_duration_seconds: total_duration.unwrap_or(0.0),
            total_tags: total_tags as u64,
        })
    }
}

/// Convert a database row to a Video model.
fn video_from_row(row: &sqlx::sqlite::SqliteRow) -> Video {
    let tags_str: Option<String> = row.get("tags");
    let tags = tags_str
        .map(|s| s.split(',').map(String::from).collect())
        .unwrap_or_default();

    let status_str: String = row.get("status");
    let status = VideoStatus::from_str(&status_str).unwrap_or_default();

    let created_at_str: String = row.get("created_at");
    let updated_at_str: String = row.get("updated_at");

    Video {
        id: row.get("id"),
        title: row.get("title"),
        description: row.get("description"),
        tags,
        file_path: row.get("file_path"),
        file_size: row.get::<i64, _>("file_size") as u64,
        mime_type: row.get("mime_type"),
        duration_seconds: row.get("duration_seconds"),
        width: row.get::<Option<i32>, _>("width").map(|w| w as u32),
        height: row.get::<Option<i32>, _>("height").map(|h| h as u32),
        codec: row.get("codec"),
        bitrate: row.get::<Option<i64>, _>("bitrate").map(|b| b as u64),
        status,
        thumbnail_path: row.get("thumbnail_path"),
        created_at: DateTime::parse_from_rfc3339(&created_at_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now()),
        updated_at: DateTime::parse_from_rfc3339(&updated_at_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now()),
    }
}
