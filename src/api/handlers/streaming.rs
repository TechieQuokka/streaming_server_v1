//! Streaming handlers for video playback.
//!
//! Implements progressive download with HTTP range requests for efficient
//! video streaming. Supports partial content delivery for seeking support
//! in video players.

use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Default chunk size for streaming (2MB)
/// This provides a good balance between memory usage and network efficiency
const DEFAULT_CHUNK_SIZE: u64 = 2 * 1024 * 1024;

/// GET /stream/:id - Stream video file with range support
///
/// Implements HTTP Range Requests (RFC 7233) for progressive video download.
/// Supports:
/// - Full file download (no Range header)
/// - Partial content with byte ranges (Range: bytes=start-end)
/// - Open-ended ranges (Range: bytes=start-)
///
/// Response headers include:
/// - Accept-Ranges: bytes (advertises range support)
/// - Content-Range: bytes start-end/total (for partial content)
/// - Cache-Control: for client-side caching
pub async fn stream_video(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> AppResult<Response> {
    // Get video file path
    let file_path = state
        .video_service
        .get_video_file_path(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Video {} not found", id)))?;

    // Get video metadata for MIME type
    let video = state
        .video_service
        .get_video(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Video {} not found", id)))?;

    // Open file and get size
    let file = tokio::fs::File::open(&file_path)
        .await
        .map_err(|e| AppError::NotFound(format!("Video file not found: {}", e)))?;

    let metadata = file.metadata().await.map_err(|e| {
        AppError::Internal(anyhow::anyhow!("Failed to read file metadata: {}", e))
    })?;
    let file_size = metadata.len();

    // Parse Range header
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_range_header);

    let mime_type = video.mime_type.clone();

    // Generate ETag based on file path and modification time
    let etag = generate_etag(&file_path, &metadata);

    // Check If-None-Match for caching
    if let Some(if_none_match) = headers.get(header::IF_NONE_MATCH) {
        if if_none_match.to_str().ok() == Some(&etag) {
            return Ok(Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .body(Body::empty())
                .unwrap());
        }
    }

    match range {
        Some((start, end)) => {
            // Validate range
            if start >= file_size {
                return Ok(Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{}", file_size))
                    .body(Body::empty())
                    .unwrap());
            }

            // Clamp end to file size, with a maximum chunk size for memory efficiency
            let end = end
                .map(|e| e.min(file_size - 1))
                .unwrap_or_else(|| (start + DEFAULT_CHUNK_SIZE - 1).min(file_size - 1));
            let length = end - start + 1;

            // Use chunked streaming for large ranges to avoid loading entire chunk into memory
            let body = if length > DEFAULT_CHUNK_SIZE {
                // For large ranges, stream in chunks
                create_range_stream(file, start, length).await?
            } else {
                // For smaller ranges, read into buffer (more efficient for small seeks)
                let mut file = file;
                let mut buf = vec![0u8; length as usize];

                file.seek(std::io::SeekFrom::Start(start))
                    .await
                    .map_err(|e| AppError::Internal(anyhow::anyhow!("Seek failed: {}", e)))?;

                file.read_exact(&mut buf)
                    .await
                    .map_err(|e| AppError::Internal(anyhow::anyhow!("Read failed: {}", e)))?;

                Body::from(buf)
            };

            let content_range = format!("bytes {}-{}/{}", start, end, file_size);

            Ok(Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_TYPE, &mime_type)
                .header(header::CONTENT_LENGTH, length.to_string())
                .header(header::CONTENT_RANGE, content_range)
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::ETAG, &etag)
                .header(header::CACHE_CONTROL, "public, max-age=3600")
                // CORS headers for cross-origin streaming
                .header(header::ACCESS_CONTROL_EXPOSE_HEADERS, "Content-Range, Accept-Ranges, Content-Length")
                .body(body)
                .unwrap())
        }
        None => {
            // Full file response using streaming
            let stream = ReaderStream::new(file);
            let body = Body::from_stream(stream);

            Ok(Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, &mime_type)
                .header(header::CONTENT_LENGTH, file_size.to_string())
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::ETAG, &etag)
                .header(header::CACHE_CONTROL, "public, max-age=3600")
                // CORS headers for cross-origin streaming
                .header(header::ACCESS_CONTROL_EXPOSE_HEADERS, "Content-Range, Accept-Ranges, Content-Length")
                .body(body)
                .unwrap())
        }
    }
}

/// Create a streaming body for large range requests.
/// Uses tokio's async file reading with a bounded buffer.
async fn create_range_stream(
    mut file: tokio::fs::File,
    start: u64,
    length: u64,
) -> AppResult<Body> {
    file.seek(std::io::SeekFrom::Start(start))
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Seek failed: {}", e)))?;

    // Create a take reader to limit bytes read
    let limited_reader = file.take(length);
    let stream = ReaderStream::new(limited_reader);

    Ok(Body::from_stream(stream))
}

/// Generate an ETag based on file path and modification time.
fn generate_etag(file_path: &str, metadata: &std::fs::Metadata) -> String {
    use std::hash::{Hash, Hasher};
    use std::collections::hash_map::DefaultHasher;

    let mut hasher = DefaultHasher::new();
    file_path.hash(&mut hasher);

    if let Ok(modified) = metadata.modified() {
        modified.hash(&mut hasher);
    }

    metadata.len().hash(&mut hasher);

    format!("\"{}\"", hasher.finish())
}

/// GET /thumbnail/:id - Get video thumbnail
///
/// Returns the thumbnail image for a video. If no thumbnail exists yet,
/// this endpoint will attempt to generate one on-demand (if the video exists).
///
/// Response headers include:
/// - ETag: for cache validation
/// - Cache-Control: aggressive caching (24 hours)
/// - Last-Modified: file modification time
pub async fn get_thumbnail(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> AppResult<Response> {
    // First, try to get existing thumbnail
    let thumbnail_path = state
        .video_service
        .get_thumbnail_path(&id)
        .await?;

    let thumbnail_path = match thumbnail_path {
        Some(path) => path,
        None => {
            // Thumbnail doesn't exist, try to generate on-demand
            tracing::info!(video_id = %id, "Generating thumbnail on-demand");

            state
                .video_service
                .generate_thumbnail_on_demand(&id)
                .await?
                .ok_or_else(|| AppError::NotFound(format!("Video {} not found", id)))?
        }
    };

    // Read file metadata for caching headers
    let metadata = tokio::fs::metadata(&thumbnail_path)
        .await
        .map_err(|e| AppError::NotFound(format!("Thumbnail file not found: {}", e)))?;

    // Generate ETag
    let etag = {
        use std::hash::{Hash, Hasher};
        use std::collections::hash_map::DefaultHasher;

        let mut hasher = DefaultHasher::new();
        thumbnail_path.hash(&mut hasher);
        if let Ok(modified) = metadata.modified() {
            modified.hash(&mut hasher);
        }
        metadata.len().hash(&mut hasher);
        format!("\"{}\"", hasher.finish())
    };

    // Check If-None-Match for caching
    if let Some(if_none_match) = headers.get(header::IF_NONE_MATCH) {
        if if_none_match.to_str().ok() == Some(&etag) {
            return Ok(Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .header(header::ETAG, &etag)
                .body(Body::empty())
                .unwrap());
        }
    }

    // Read thumbnail data
    let data = tokio::fs::read(&thumbnail_path)
        .await
        .map_err(|e| AppError::NotFound(format!("Thumbnail file not found: {}", e)))?;

    // Build Last-Modified header
    let last_modified = metadata
        .modified()
        .ok()
        .and_then(|t| {
            let datetime: chrono::DateTime<chrono::Utc> = t.into();
            Some(datetime.format("%a, %d %b %Y %H:%M:%S GMT").to_string())
        });

    let mut response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/jpeg")
        .header(header::CONTENT_LENGTH, data.len().to_string())
        .header(header::CACHE_CONTROL, "public, max-age=86400, immutable")
        .header(header::ETAG, &etag)
        // CORS headers for cross-origin thumbnail access
        .header(header::ACCESS_CONTROL_EXPOSE_HEADERS, "ETag, Last-Modified");

    if let Some(lm) = last_modified {
        response = response.header(header::LAST_MODIFIED, lm);
    }

    Ok(response.body(Body::from(data)).unwrap())
}

/// POST /thumbnail/:id/generate - Force regenerate thumbnail
///
/// Triggers regeneration of a video's thumbnail, useful if the original
/// was corrupted or if a different frame is desired.
pub async fn regenerate_thumbnail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Response> {
    tracing::info!(video_id = %id, "Force regenerating thumbnail");

    let path = state
        .video_service
        .regenerate_thumbnail(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Video {} not found", id)))?;

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(format!(r#"{{"status":"ok","path":"{}"}}"#, path)))
        .unwrap())
}

/// Parse HTTP Range header.
/// Returns (start, Option<end>) for "bytes=start-end" format.
fn parse_range_header(header: &str) -> Option<(u64, Option<u64>)> {
    let header = header.strip_prefix("bytes=")?;
    let mut parts = header.split('-');

    let start = parts.next()?.parse::<u64>().ok()?;
    let end = parts.next().and_then(|s| {
        if s.is_empty() {
            None
        } else {
            s.parse::<u64>().ok()
        }
    });

    Some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_range_header() {
        // Standard range formats
        assert_eq!(parse_range_header("bytes=0-499"), Some((0, Some(499))));
        assert_eq!(parse_range_header("bytes=500-999"), Some((500, Some(999))));
        assert_eq!(parse_range_header("bytes=0-"), Some((0, None)));
        assert_eq!(parse_range_header("bytes=1000-"), Some((1000, None)));

        // Invalid formats
        assert_eq!(parse_range_header("invalid"), None);
        assert_eq!(parse_range_header("bytes="), None);
        assert_eq!(parse_range_header("bytes=-500"), None);
        assert_eq!(parse_range_header("kilobytes=0-500"), None);
    }

    #[test]
    fn test_generate_etag() {
        use std::fs::File;
        use std::io::Write;

        // Create a temp file for testing
        let temp_dir = std::env::temp_dir();
        let temp_file = temp_dir.join("test_etag_file.txt");
        {
            let mut file = File::create(&temp_file).unwrap();
            file.write_all(b"test content").unwrap();
        }

        let metadata = std::fs::metadata(&temp_file).unwrap();
        let etag = generate_etag(&temp_file.to_string_lossy(), &metadata);

        // ETag should be quoted
        assert!(etag.starts_with('"'));
        assert!(etag.ends_with('"'));

        // Same file should produce same ETag
        let etag2 = generate_etag(&temp_file.to_string_lossy(), &metadata);
        assert_eq!(etag, etag2);

        // Cleanup
        std::fs::remove_file(temp_file).ok();
    }

    #[test]
    fn test_default_chunk_size() {
        // Chunk size should be 2MB
        assert_eq!(DEFAULT_CHUNK_SIZE, 2 * 1024 * 1024);
    }
}
