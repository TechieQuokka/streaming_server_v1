//! Application-wide error types.
//!
//! This module defines error types for each layer of the application:
//! - `AppError` - Top-level application errors
//! - `ServiceError` - Business logic errors (service layer)
//! - `RepositoryError` - Database operation errors (storage layer)
//! - `StorageError` - File storage errors (storage layer)
//!
//! ## Error Response Format
//!
//! All errors are returned as JSON with the following structure:
//! ```json
//! {
//!   "error": {
//!     "code": "ERROR_CODE",
//!     "message": "Human-readable error message",
//!     "details": { /* optional additional context */ },
//!     "request_id": "optional-request-id"
//!   }
//! }
//! ```

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

// =============================================================================
// Error Response Types
// =============================================================================

/// Standard error response body returned by the API.
#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: ErrorBody,
}

/// Error body containing error details.
#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorBody {
    /// Machine-readable error code (e.g., "VIDEO_NOT_FOUND", "VALIDATION_ERROR")
    pub code: String,
    /// Human-readable error message
    pub message: String,
    /// HTTP status code
    pub status: u16,
    /// Optional additional details for debugging
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
    /// Request ID for tracing (if available)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

impl ErrorResponse {
    /// Create a new error response.
    pub fn new(code: impl Into<String>, message: impl Into<String>, status: StatusCode) -> Self {
        Self {
            error: ErrorBody {
                code: code.into(),
                message: message.into(),
                status: status.as_u16(),
                details: None,
                request_id: None,
            },
        }
    }

    /// Add details to the error response.
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.error.details = Some(details);
        self
    }

    /// Add request ID to the error response.
    pub fn with_request_id(mut self, request_id: impl Into<String>) -> Self {
        self.error.request_id = Some(request_id.into());
        self
    }
}

// =============================================================================
// Application Error (Top Level)
// =============================================================================

/// Top-level application error that can be converted to HTTP responses.
#[derive(Debug, Error)]
pub enum AppError {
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

    #[error("Rate limit exceeded")]
    RateLimitExceeded,

    #[error("Request timeout")]
    Timeout,

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Internal server error")]
    Internal(#[from] anyhow::Error),

    #[error("Service error: {0}")]
    Service(#[from] ServiceError),

    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),
}

impl AppError {
    /// Get the error code string for this error.
    pub fn error_code(&self) -> &'static str {
        match self {
            AppError::NotFound(_) => "NOT_FOUND",
            AppError::BadRequest(_) => "BAD_REQUEST",
            AppError::Validation(_) => "VALIDATION_ERROR",
            AppError::FileTooLarge => "FILE_TOO_LARGE",
            AppError::UnsupportedMediaType(_) => "UNSUPPORTED_MEDIA_TYPE",
            AppError::RateLimitExceeded => "RATE_LIMIT_EXCEEDED",
            AppError::Timeout => "REQUEST_TIMEOUT",
            AppError::Conflict(_) => "CONFLICT",
            AppError::Internal(_) => "INTERNAL_ERROR",
            AppError::Service(_) => "SERVICE_ERROR",
            AppError::Config(_) => "CONFIG_ERROR",
        }
    }

    /// Get the HTTP status code for this error.
    pub fn status_code(&self) -> StatusCode {
        match self {
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
            AppError::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            AppError::FileTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            AppError::UnsupportedMediaType(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            AppError::RateLimitExceeded => StatusCode::TOO_MANY_REQUESTS,
            AppError::Timeout => StatusCode::REQUEST_TIMEOUT,
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::Internal(_) | AppError::Config(_) => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::Service(e) => e.status_code(),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        // Log the error with appropriate level
        match &self {
            AppError::Internal(e) => {
                tracing::error!(error = %e, error_code = %self.error_code(), "Internal server error");
            }
            AppError::Config(e) => {
                tracing::error!(error = %e, error_code = %self.error_code(), "Configuration error");
            }
            AppError::Service(e) => {
                return e.clone().into_response();
            }
            AppError::RateLimitExceeded => {
                tracing::warn!(error_code = %self.error_code(), "Rate limit exceeded");
            }
            _ => {
                tracing::debug!(error = %self, error_code = %self.error_code(), "Request error");
            }
        }

        let status = self.status_code();
        let message = match &self {
            AppError::Internal(_) | AppError::Config(_) => {
                // Don't expose internal error details to clients
                "An internal error occurred".to_string()
            }
            _ => self.to_string(),
        };

        let response = ErrorResponse::new(self.error_code(), message, status);
        (status, Json(response)).into_response()
    }
}

// =============================================================================
// Service Error (Business Logic Layer)
// =============================================================================

/// Errors that can occur in the service layer.
#[derive(Debug, Error, Clone)]
pub enum ServiceError {
    #[error("Video not found: {0}")]
    VideoNotFound(String),

    #[error("Tag not found: {0}")]
    TagNotFound(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Repository error: {0}")]
    Repository(String),

    #[error("Metadata extraction failed: {0}")]
    MetadataExtractionFailed(String),

    #[error("Thumbnail generation failed: {0}")]
    ThumbnailGenerationFailed(String),

    #[error("File type not supported: {0}")]
    UnsupportedFileType(String),

    #[error("Video processing in progress: {0}")]
    ProcessingInProgress(String),

    #[error("Operation failed: {0}")]
    OperationFailed(String),
}

impl ServiceError {
    /// Get the error code string for this error.
    pub fn error_code(&self) -> &'static str {
        match self {
            ServiceError::VideoNotFound(_) => "VIDEO_NOT_FOUND",
            ServiceError::TagNotFound(_) => "TAG_NOT_FOUND",
            ServiceError::InvalidInput(_) => "INVALID_INPUT",
            ServiceError::Storage(_) => "STORAGE_ERROR",
            ServiceError::Repository(_) => "DATABASE_ERROR",
            ServiceError::MetadataExtractionFailed(_) => "METADATA_EXTRACTION_FAILED",
            ServiceError::ThumbnailGenerationFailed(_) => "THUMBNAIL_GENERATION_FAILED",
            ServiceError::UnsupportedFileType(_) => "UNSUPPORTED_FILE_TYPE",
            ServiceError::ProcessingInProgress(_) => "PROCESSING_IN_PROGRESS",
            ServiceError::OperationFailed(_) => "OPERATION_FAILED",
        }
    }

    /// Get the HTTP status code for this error.
    pub fn status_code(&self) -> StatusCode {
        match self {
            ServiceError::VideoNotFound(_) | ServiceError::TagNotFound(_) => StatusCode::NOT_FOUND,
            ServiceError::InvalidInput(_) => StatusCode::BAD_REQUEST,
            ServiceError::UnsupportedFileType(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ServiceError::ProcessingInProgress(_) => StatusCode::CONFLICT,
            ServiceError::Storage(_)
            | ServiceError::Repository(_)
            | ServiceError::MetadataExtractionFailed(_)
            | ServiceError::ThumbnailGenerationFailed(_)
            | ServiceError::OperationFailed(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Check if this is an internal error that should not expose details.
    pub fn is_internal(&self) -> bool {
        matches!(
            self,
            ServiceError::Storage(_)
                | ServiceError::Repository(_)
                | ServiceError::MetadataExtractionFailed(_)
                | ServiceError::ThumbnailGenerationFailed(_)
        )
    }
}

impl IntoResponse for ServiceError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let error_code = self.error_code();

        // Log internal errors at error level, client errors at debug level
        if self.is_internal() {
            tracing::error!(
                error = %self,
                error_code = %error_code,
                "Service layer error"
            );
        } else {
            tracing::debug!(
                error = %self,
                error_code = %error_code,
                "Service request error"
            );
        }

        // Don't expose internal error details to clients
        let message = if self.is_internal() {
            match &self {
                ServiceError::Storage(_) => "A storage error occurred".to_string(),
                ServiceError::Repository(_) => "A database error occurred".to_string(),
                ServiceError::MetadataExtractionFailed(_) => {
                    "Failed to process video metadata".to_string()
                }
                ServiceError::ThumbnailGenerationFailed(_) => {
                    "Failed to generate thumbnail".to_string()
                }
                _ => "An internal error occurred".to_string(),
            }
        } else {
            self.to_string()
        };

        let response = ErrorResponse::new(error_code, message, status);
        (status, Json(response)).into_response()
    }
}

impl From<RepositoryError> for ServiceError {
    fn from(err: RepositoryError) -> Self {
        ServiceError::Repository(err.to_string())
    }
}

impl From<StorageError> for ServiceError {
    fn from(err: StorageError) -> Self {
        ServiceError::Storage(err.to_string())
    }
}

// =============================================================================
// Repository Error (Database Layer)
// =============================================================================

/// Errors that can occur in the repository layer.
#[derive(Debug, Error)]
pub enum RepositoryError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Migration error: {0}")]
    Migration(String),

    #[error("Record not found")]
    NotFound,

    #[error("Duplicate key: {0}")]
    DuplicateKey(String),
}

// =============================================================================
// Storage Error (File System Layer)
// =============================================================================

/// Errors that can occur in the file storage layer.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("File not found: {0}")]
    FileNotFound(String),

    #[error("Path traversal attempt detected")]
    PathTraversal,

    #[error("Invalid file format")]
    InvalidFileFormat,

    #[error("File already exists: {0}")]
    FileExists(String),
}

// =============================================================================
// Result Type Aliases
// =============================================================================

/// Result type for application operations
pub type AppResult<T> = Result<T, AppError>;

/// Result type for service operations
pub type ServiceResult<T> = Result<T, ServiceError>;

/// Result type for repository operations
pub type RepoResult<T> = Result<T, RepositoryError>;

/// Result type for storage operations
pub type StorageResult<T> = Result<T, StorageError>;
