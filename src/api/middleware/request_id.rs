//! Request ID middleware for request tracing.
//!
//! Adds a unique request ID to each request for tracing and debugging.

use axum::{
    body::Body,
    http::{HeaderValue, Request},
    middleware::Next,
    response::Response,
};
use std::sync::atomic::{AtomicU64, Ordering};

/// Request ID header name.
pub const REQUEST_ID_HEADER: &str = "X-Request-ID";

/// Counter for generating unique request IDs.
static REQUEST_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Request ID wrapper for extracting from requests.
#[derive(Clone, Debug)]
pub struct RequestId(pub String);

impl RequestId {
    /// Generate a new unique request ID.
    pub fn new() -> Self {
        let count = REQUEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        Self(format!("{:x}-{:x}", timestamp, count))
    }
}

impl Default for RequestId {
    fn default() -> Self {
        Self::new()
    }
}

/// Request ID layer for use with axum.
#[derive(Clone, Default)]
pub struct RequestIdLayer;

impl RequestIdLayer {
    /// Create a new request ID layer.
    pub fn new() -> Self {
        Self
    }
}

/// Middleware function for adding request IDs.
pub async fn request_id_middleware(mut request: Request<Body>, next: Next) -> Response {
    // Check if request already has an ID (e.g., from upstream proxy)
    let request_id = request
        .headers()
        .get(REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|s| RequestId(s.to_string()))
        .unwrap_or_else(RequestId::new);

    // Store in request extensions for handlers to access
    request.extensions_mut().insert(request_id.clone());

    // Run the rest of the middleware/handler chain
    let mut response = next.run(request).await;

    // Add request ID to response headers
    if let Ok(header_value) = HeaderValue::from_str(&request_id.0) {
        response.headers_mut().insert(REQUEST_ID_HEADER, header_value);
    }

    response
}

/// Extension trait for extracting RequestId from request extensions.
#[allow(dead_code)]
pub trait RequestIdExt {
    /// Get the request ID from the request extensions.
    fn request_id(&self) -> Option<&RequestId>;
}

impl<B> RequestIdExt for Request<B> {
    fn request_id(&self) -> Option<&RequestId> {
        self.extensions().get::<RequestId>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_id_generation() {
        let id1 = RequestId::new();
        let id2 = RequestId::new();

        // IDs should be unique
        assert_ne!(id1.0, id2.0);

        // IDs should contain expected format (timestamp-counter)
        assert!(id1.0.contains('-'));
        assert!(id2.0.contains('-'));
    }

    #[test]
    fn test_request_id_format() {
        let id = RequestId::new();
        let parts: Vec<&str> = id.0.split('-').collect();

        assert_eq!(parts.len(), 2);
        // Both parts should be valid hex
        assert!(u128::from_str_radix(parts[0], 16).is_ok());
        assert!(u64::from_str_radix(parts[1], 16).is_ok());
    }
}
