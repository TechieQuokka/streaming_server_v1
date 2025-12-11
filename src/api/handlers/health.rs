//! Health check handler.

use axum::Json;

use crate::api::dto::HealthResponse;

/// GET /health - Server health check
pub async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse::default())
}
