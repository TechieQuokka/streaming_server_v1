//! FFmpeg thumbnail generation service.

use std::path::Path;
use tokio::process::Command;

use crate::error::{ServiceError, ServiceResult};

/// Service for generating video thumbnails using FFmpeg.
pub struct ThumbnailService {
    ffmpeg_path: String,
    thumbnail_time: String,
    thumbnail_width: u32,
}

impl ThumbnailService {
    /// Create a new thumbnail service.
    pub fn new(
        ffmpeg_path: impl Into<String>,
        thumbnail_time: impl Into<String>,
        thumbnail_width: u32,
    ) -> Self {
        Self {
            ffmpeg_path: ffmpeg_path.into(),
            thumbnail_time: thumbnail_time.into(),
            thumbnail_width,
        }
    }

    /// Generate a thumbnail from a video file.
    ///
    /// # Arguments
    /// * `video_path` - Path to the source video file
    /// * `output_path` - Path where the thumbnail should be saved
    ///
    /// # Returns
    /// The output path if successful.
    pub async fn generate(&self, video_path: &str, output_path: &str) -> ServiceResult<String> {
        tracing::debug!(
            video = %video_path,
            output = %output_path,
            "Generating thumbnail"
        );

        // Ensure output directory exists
        if let Some(parent) = Path::new(output_path).parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|e| {
                ServiceError::ThumbnailGenerationFailed(format!(
                    "Failed to create output directory: {}",
                    e
                ))
            })?;
        }

        let scale_filter = format!("scale={}:-1", self.thumbnail_width);

        let output = Command::new(&self.ffmpeg_path)
            .args([
                "-y",                   // Overwrite output
                "-ss",                  // Seek position
                &self.thumbnail_time,
                "-i",                   // Input file
                video_path,
                "-vframes",             // Number of frames
                "1",
                "-vf",                  // Video filter
                &scale_filter,
                "-q:v",                 // Quality (2 = high quality)
                "2",
                output_path,
            ])
            .output()
            .await
            .map_err(|e| {
                ServiceError::ThumbnailGenerationFailed(format!("Failed to run ffmpeg: {}", e))
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            // Try with a different time position (beginning of video)
            tracing::warn!(
                error = %stderr,
                "Thumbnail generation at {} failed, trying at 00:00:01",
                self.thumbnail_time
            );

            return self.generate_at_time(video_path, output_path, "00:00:01").await;
        }

        // Verify the thumbnail was created
        if !Path::new(output_path).exists() {
            return Err(ServiceError::ThumbnailGenerationFailed(
                "Thumbnail file was not created".to_string(),
            ));
        }

        tracing::debug!(output = %output_path, "Thumbnail generated successfully");
        Ok(output_path.to_string())
    }

    /// Generate thumbnail at a specific time position.
    async fn generate_at_time(
        &self,
        video_path: &str,
        output_path: &str,
        time: &str,
    ) -> ServiceResult<String> {
        let scale_filter = format!("scale={}:-1", self.thumbnail_width);

        let output = Command::new(&self.ffmpeg_path)
            .args([
                "-y",
                "-ss",
                time,
                "-i",
                video_path,
                "-vframes",
                "1",
                "-vf",
                &scale_filter,
                "-q:v",
                "2",
                output_path,
            ])
            .output()
            .await
            .map_err(|e| {
                ServiceError::ThumbnailGenerationFailed(format!("Failed to run ffmpeg: {}", e))
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ServiceError::ThumbnailGenerationFailed(format!(
                "ffmpeg failed: {}",
                stderr
            )));
        }

        if !Path::new(output_path).exists() {
            return Err(ServiceError::ThumbnailGenerationFailed(
                "Thumbnail file was not created".to_string(),
            ));
        }

        Ok(output_path.to_string())
    }

    /// Check if FFmpeg is available.
    pub async fn is_available(&self) -> bool {
        Command::new(&self.ffmpeg_path)
            .arg("-version")
            .output()
            .await
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}
