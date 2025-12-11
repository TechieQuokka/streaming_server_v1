//! FFprobe metadata extraction service.

use serde::Deserialize;
use tokio::process::Command;

use crate::error::{ServiceError, ServiceResult};
use crate::models::VideoMetadata;

/// FFprobe output structure for JSON parsing.
#[derive(Debug, Deserialize)]
struct FFprobeOutput {
    format: Option<FFprobeFormat>,
    streams: Option<Vec<FFprobeStream>>,
}

#[derive(Debug, Deserialize)]
struct FFprobeFormat {
    duration: Option<String>,
    #[allow(dead_code)]
    size: Option<String>,
    bit_rate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FFprobeStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

/// Service for extracting video metadata using FFprobe.
pub struct FFprobeService {
    ffprobe_path: String,
}

impl FFprobeService {
    /// Create a new FFprobe service.
    pub fn new(ffprobe_path: impl Into<String>) -> Self {
        Self {
            ffprobe_path: ffprobe_path.into(),
        }
    }

    /// Extract metadata from a video file.
    pub async fn extract_metadata(&self, file_path: &str) -> ServiceResult<VideoMetadata> {
        tracing::debug!(path = %file_path, "Extracting video metadata");

        let output = Command::new(&self.ffprobe_path)
            .args([
                "-v",
                "quiet",
                "-print_format",
                "json",
                "-show_format",
                "-show_streams",
                file_path,
            ])
            .output()
            .await
            .map_err(|e| {
                ServiceError::MetadataExtractionFailed(format!("Failed to run ffprobe: {}", e))
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ServiceError::MetadataExtractionFailed(format!(
                "ffprobe failed: {}",
                stderr
            )));
        }

        let probe: FFprobeOutput = serde_json::from_slice(&output.stdout).map_err(|e| {
            ServiceError::MetadataExtractionFailed(format!("Failed to parse ffprobe output: {}", e))
        })?;

        // Find video stream
        let video_stream = probe
            .streams
            .as_ref()
            .and_then(|streams| {
                streams
                    .iter()
                    .find(|s| s.codec_type.as_deref() == Some("video"))
            });

        let format = probe.format.as_ref();

        let metadata = VideoMetadata {
            duration: format.and_then(|f| f.duration.as_ref().and_then(|d| d.parse().ok())),
            width: video_stream.and_then(|s| s.width),
            height: video_stream.and_then(|s| s.height),
            codec: video_stream.and_then(|s| s.codec_name.clone()),
            bitrate: format.and_then(|f| f.bit_rate.as_ref().and_then(|b| b.parse().ok())),
            mime_type: detect_mime_type(file_path),
        };

        tracing::debug!(
            duration = ?metadata.duration,
            resolution = ?metadata.width.zip(metadata.height),
            codec = ?metadata.codec,
            "Extracted video metadata"
        );

        Ok(metadata)
    }

    /// Check if FFprobe is available.
    pub async fn is_available(&self) -> bool {
        Command::new(&self.ffprobe_path)
            .arg("-version")
            .output()
            .await
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}

/// Detect MIME type from file path extension.
fn detect_mime_type(path: &str) -> String {
    mime_guess::from_path(path)
        .first()
        .map(|m| m.to_string())
        .unwrap_or_else(|| "video/mp4".to_string())
}
