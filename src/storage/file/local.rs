//! Local filesystem storage backend.

use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::AsyncWriteExt;

use crate::error::{StorageError, StorageResult};

/// Local filesystem storage backend.
pub struct LocalStorage {
    base_path: PathBuf,
}

impl LocalStorage {
    /// Create a new LocalStorage instance.
    ///
    /// Creates the videos and thumbnails directories if they don't exist.
    pub async fn new(base_path: impl AsRef<Path>) -> StorageResult<Self> {
        let base_path = base_path.as_ref().to_path_buf();

        // Ensure directories exist
        fs::create_dir_all(base_path.join("videos")).await?;
        fs::create_dir_all(base_path.join("thumbnails")).await?;

        Ok(Self { base_path })
    }

    /// Get the base path.
    pub fn base_path(&self) -> &Path {
        &self.base_path
    }

    /// Resolve a relative path to an absolute path.
    fn resolve_path(&self, relative_path: &str) -> PathBuf {
        self.base_path.join(relative_path)
    }

    /// Get the full filesystem path for a relative path.
    pub fn full_path(&self, relative_path: &str) -> PathBuf {
        self.resolve_path(relative_path)
    }

    /// Store video file data.
    ///
    /// Detects the video format from magic bytes and stores with appropriate extension.
    pub async fn store_video(&self, id: &str, data: &[u8]) -> StorageResult<String> {
        let extension = detect_video_extension(data)?;
        let relative_path = format!("videos/{}.{}", id, extension);
        let full_path = self.resolve_path(&relative_path);

        let mut file = fs::File::create(&full_path).await?;
        file.write_all(data).await?;
        file.sync_all().await?;

        tracing::debug!(
            path = %relative_path,
            size = data.len(),
            "Stored video file"
        );

        Ok(relative_path)
    }

    /// Store video file with explicit extension (for streaming writes).
    pub async fn store_video_with_extension(
        &self,
        id: &str,
        extension: &str,
        data: &[u8],
    ) -> StorageResult<String> {
        let relative_path = format!("videos/{}.{}", id, extension);
        let full_path = self.resolve_path(&relative_path);

        let mut file = fs::File::create(&full_path).await?;
        file.write_all(data).await?;
        file.sync_all().await?;

        Ok(relative_path)
    }

    /// Store thumbnail image data.
    pub async fn store_thumbnail(&self, id: &str, data: &[u8]) -> StorageResult<String> {
        let relative_path = format!("thumbnails/{}.jpg", id);
        let full_path = self.resolve_path(&relative_path);

        let mut file = fs::File::create(&full_path).await?;
        file.write_all(data).await?;
        file.sync_all().await?;

        tracing::debug!(path = %relative_path, "Stored thumbnail");

        Ok(relative_path)
    }

    /// Open a file for reading.
    pub async fn get_file(&self, path: &str) -> StorageResult<fs::File> {
        let full_path = self.resolve_path(path);

        // Security check: prevent path traversal
        let canonical = full_path
            .canonicalize()
            .map_err(|_| StorageError::FileNotFound(path.to_string()))?;

        let base_canonical = self
            .base_path
            .canonicalize()
            .map_err(|e| StorageError::Io(e))?;

        if !canonical.starts_with(&base_canonical) {
            return Err(StorageError::PathTraversal);
        }

        fs::File::open(&canonical)
            .await
            .map_err(|_| StorageError::FileNotFound(path.to_string()))
    }

    /// Get file size in bytes.
    pub async fn get_size(&self, path: &str) -> StorageResult<u64> {
        let full_path = self.resolve_path(path);
        let metadata = fs::metadata(&full_path).await?;
        Ok(metadata.len())
    }

    /// Delete a file.
    pub async fn delete(&self, path: &str) -> StorageResult<()> {
        let full_path = self.resolve_path(path);

        // Security check: prevent path traversal
        if let Ok(canonical) = full_path.canonicalize() {
            if let Ok(base_canonical) = self.base_path.canonicalize() {
                if !canonical.starts_with(&base_canonical) {
                    return Err(StorageError::PathTraversal);
                }
            }
        }

        // Ignore error if file doesn't exist
        let _ = fs::remove_file(&full_path).await;
        Ok(())
    }

    /// Check if a file exists.
    pub async fn exists(&self, path: &str) -> StorageResult<bool> {
        let full_path = self.resolve_path(path);
        Ok(full_path.exists())
    }
}

/// Detect video format from magic bytes.
fn detect_video_extension(data: &[u8]) -> StorageResult<&'static str> {
    if data.len() < 12 {
        return Err(StorageError::InvalidFileFormat);
    }

    // Check magic bytes
    // MP4/MOV (ftyp box)
    if data.len() >= 8 && &data[4..8] == b"ftyp" {
        return Ok("mp4");
    }

    // WebM/MKV (EBML header)
    if data.len() >= 4 && data[..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return Ok("mkv");
    }

    // AVI (RIFF....AVI)
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"AVI " {
        return Ok("avi");
    }

    // WebM specific check (after EBML header)
    if data.len() >= 31 {
        // Look for webm doctype
        for i in 0..data.len().saturating_sub(4) {
            if &data[i..i + 4] == b"webm" {
                return Ok("webm");
            }
        }
    }

    Err(StorageError::InvalidFileFormat)
}

/// Detect video extension from filename.
pub fn extension_from_filename(filename: &str) -> Option<&'static str> {
    let ext = filename.rsplit('.').next()?.to_lowercase();
    match ext.as_str() {
        "mp4" | "m4v" => Some("mp4"),
        "mkv" => Some("mkv"),
        "webm" => Some("webm"),
        "avi" => Some("avi"),
        "mov" => Some("mov"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_mp4() {
        // ftyp box signature
        let mp4_data = [0x00, 0x00, 0x00, 0x20, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm'];
        assert_eq!(detect_video_extension(&mp4_data).unwrap(), "mp4");
    }

    #[test]
    fn test_detect_mkv() {
        // EBML header
        let mkv_data = [0x1A, 0x45, 0xDF, 0xA3, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        assert_eq!(detect_video_extension(&mkv_data).unwrap(), "mkv");
    }

    #[test]
    fn test_detect_avi() {
        let avi_data = [b'R', b'I', b'F', b'F', 0x00, 0x00, 0x00, 0x00, b'A', b'V', b'I', b' '];
        assert_eq!(detect_video_extension(&avi_data).unwrap(), "avi");
    }

    #[test]
    fn test_extension_from_filename() {
        assert_eq!(extension_from_filename("video.mp4"), Some("mp4"));
        assert_eq!(extension_from_filename("video.MKV"), Some("mkv"));
        assert_eq!(extension_from_filename("video.txt"), None);
    }
}
