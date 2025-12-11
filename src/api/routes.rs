//! Router configuration for the API.
//!
//! Configures routing, CORS, and middleware for the VOD streaming server.

use axum::{
    http::{header, HeaderValue, Method},
    middleware,
    routing::{delete, get, patch, post, put},
    Router,
};
use std::sync::Arc;
use std::time::Duration;
use tower_http::{
    cors::CorsLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

use crate::api::handlers;
use crate::api::middleware::{
    rate_limit_middleware_simple, request_id_middleware, RateLimitState,
};
use crate::api::openapi;
use crate::config::CorsConfig;
use crate::state::AppState;

/// Create the main application router.
pub fn create_router(state: AppState) -> Router {
    // CORS configuration from config, optimized for video streaming
    let cors = build_cors_layer(&state.config.cors);
    tracing::info!(
        allowed_origins = ?state.config.cors.allowed_origins,
        "CORS configured"
    );

    // API routes
    let api_routes = Router::new()
        // Video CRUD
        .route("/videos", post(handlers::upload_video))
        .route("/videos", get(handlers::list_videos))
        .route("/videos/{id}", get(handlers::get_video))
        .route("/videos/{id}", patch(handlers::update_video))
        .route("/videos/{id}", delete(handlers::delete_video))
        // Search
        .route("/search", get(handlers::search_videos))
        // Tag management
        .route("/tags", get(handlers::list_tags))
        .route("/tags", put(handlers::rename_tag))
        .route("/tags/{name}", get(handlers::get_tag))
        .route("/tags/{name}", delete(handlers::delete_tag))
        .route("/tags/bulk/add", post(handlers::bulk_add_tags))
        .route("/tags/bulk/remove", post(handlers::bulk_remove_tags))
        // Stats
        .route("/stats", get(handlers::get_stats));

    // Streaming routes
    let streaming_routes = Router::new()
        .route("/stream/{id}", get(handlers::stream_video))
        .route("/thumbnail/{id}", get(handlers::get_thumbnail))
        .route("/thumbnail/{id}/generate", post(handlers::regenerate_thumbnail));

    // Create rate limit state from config
    let rate_limit_config = crate::api::middleware::RateLimitConfig {
        enabled: state.config.rate_limit.enabled,
        requests_per_second: state.config.rate_limit.requests_per_second,
        burst_size: state.config.rate_limit.burst_size,
        cleanup_interval_secs: state.config.rate_limit.cleanup_interval_secs,
        trust_proxy_headers: state.config.rate_limit.trust_proxy_headers,
    };
    let rate_limit_state = Arc::new(RateLimitState::new(rate_limit_config));

    if state.config.rate_limit.trust_proxy_headers {
        tracing::warn!("Rate limiting: trust_proxy_headers is enabled - ensure you are behind a trusted proxy");
    }

    // Build the main router
    Router::new()
        .route("/health", get(handlers::health_check))
        .nest("/api", api_routes)
        .merge(streaming_routes)
        // Swagger UI for API documentation
        .merge(openapi::swagger_routes())
        // Request timeout (5 minutes for video uploads, but can be overridden per-route)
        .layer(TimeoutLayer::new(Duration::from_secs(300)))
        // Request ID middleware for tracing
        .layer(middleware::from_fn(request_id_middleware))
        // Rate limiting middleware
        .layer(middleware::from_fn_with_state(
            rate_limit_state,
            rate_limit_middleware_simple,
        ))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

/// Build CORS layer from configuration.
///
/// Security note: By default, only localhost origins are allowed.
/// Configure `cors.allowed_origins` in your config file for production.
fn build_cors_layer(config: &CorsConfig) -> CorsLayer {
    let cors = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
            Method::HEAD,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            header::ACCEPT,
            header::RANGE,
            header::IF_NONE_MATCH,
            header::IF_MODIFIED_SINCE,
            header::CACHE_CONTROL,
        ])
        // Expose headers for video streaming clients
        .expose_headers([
            header::CONTENT_RANGE,
            header::ACCEPT_RANGES,
            header::CONTENT_LENGTH,
            header::CONTENT_TYPE,
            header::ETAG,
            header::LAST_MODIFIED,
            header::CACHE_CONTROL,
        ])
        .allow_credentials(config.allow_credentials)
        .max_age(Duration::from_secs(config.max_age_secs));

    // Configure allowed origins
    if config.allowed_origins.is_empty() {
        // No origins allowed (same-origin only)
        tracing::warn!("CORS: No origins configured, only same-origin requests allowed");
        cors
    } else if config.allowed_origins.len() == 1 && config.allowed_origins[0] == "*" {
        // Allow any origin (NOT recommended for production)
        tracing::warn!("CORS: Allowing ANY origin - this is NOT recommended for production!");
        cors.allow_origin(tower_http::cors::Any)
    } else {
        // Allow specific origins
        let origins: Vec<HeaderValue> = config
            .allowed_origins
            .iter()
            .filter_map(|origin| {
                origin.parse::<HeaderValue>().ok().or_else(|| {
                    tracing::error!(origin = %origin, "Invalid CORS origin, skipping");
                    None
                })
            })
            .collect();

        if origins.is_empty() {
            tracing::error!("CORS: All configured origins are invalid, using defaults");
            cors
        } else {
            cors.allow_origin(origins)
        }
    }
}
