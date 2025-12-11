//! Rate limiting middleware using token bucket algorithm.
//!
//! Provides request rate limiting per IP address with configurable limits.

use axum::{
    body::Body,
    extract::{ConnectInfo, State},
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use governor::{
    clock::DefaultClock,
    middleware::NoOpMiddleware,
    state::{InMemoryState, NotKeyed},
    Quota, RateLimiter,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    num::NonZeroU32,
    sync::Arc,
    time::Duration,
};
use tokio::sync::RwLock;

use crate::error::ErrorResponse;

/// Configuration for rate limiting.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RateLimitConfig {
    /// Whether rate limiting is enabled
    pub enabled: bool,
    /// Maximum requests per interval
    pub requests_per_second: u32,
    /// Burst size (maximum tokens)
    pub burst_size: u32,
    /// Cleanup interval for stale limiters (seconds)
    pub cleanup_interval_secs: u64,
    /// Whether to trust X-Forwarded-For header for client IP detection.
    /// WARNING: Only enable this when behind a trusted reverse proxy.
    pub trust_proxy_headers: bool,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            requests_per_second: 100,
            burst_size: 50,
            cleanup_interval_secs: 300,
            trust_proxy_headers: false,
        }
    }
}

/// Type alias for the rate limiter.
type Limiter = RateLimiter<NotKeyed, InMemoryState, DefaultClock, NoOpMiddleware>;

/// Shared rate limiting state.
#[derive(Clone)]
pub struct RateLimitState {
    /// Per-IP rate limiters
    limiters: Arc<RwLock<HashMap<IpAddr, Arc<Limiter>>>>,
    /// Configuration
    config: RateLimitConfig,
    /// Quota for new limiters
    quota: Quota,
}

impl RateLimitState {
    /// Create a new rate limit state with the given configuration.
    pub fn new(config: RateLimitConfig) -> Self {
        let requests = NonZeroU32::new(config.requests_per_second).unwrap_or(NonZeroU32::MIN);
        let burst = NonZeroU32::new(config.burst_size).unwrap_or(NonZeroU32::MIN);

        // Create quota: X requests per second with burst capacity
        let quota = Quota::per_second(requests).allow_burst(burst);

        Self {
            limiters: Arc::new(RwLock::new(HashMap::new())),
            config,
            quota,
        }
    }

    /// Check if a request from the given IP is allowed.
    pub async fn check(&self, ip: IpAddr) -> bool {
        if !self.config.enabled {
            return true;
        }

        // Get or create limiter for this IP
        let limiter = {
            let limiters = self.limiters.read().await;
            limiters.get(&ip).cloned()
        };

        let limiter = match limiter {
            Some(l) => l,
            None => {
                let mut limiters = self.limiters.write().await;
                // Double-check after acquiring write lock
                if let Some(l) = limiters.get(&ip) {
                    l.clone()
                } else {
                    let new_limiter = Arc::new(RateLimiter::direct(self.quota));
                    limiters.insert(ip, new_limiter.clone());
                    new_limiter
                }
            }
        };

        // Check if request is allowed
        limiter.check().is_ok()
    }

    /// Get the number of tracked IPs.
    pub async fn tracked_ips(&self) -> usize {
        self.limiters.read().await.len()
    }

    /// Cleanup stale entries (IPs that haven't made requests recently).
    /// This should be called periodically to prevent memory leaks.
    pub async fn cleanup(&self) {
        let mut limiters = self.limiters.write().await;
        // In a real implementation, we'd track last access time
        // For now, clear entries if the map gets too large
        if limiters.len() > 10000 {
            limiters.clear();
            tracing::info!("Cleared rate limit state due to size limit");
        }
    }

    /// Start a background task to periodically clean up stale entries.
    pub fn spawn_cleanup_task(self: Arc<Self>) {
        let cleanup_interval = Duration::from_secs(self.config.cleanup_interval_secs);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(cleanup_interval);
            loop {
                interval.tick().await;
                self.cleanup().await;
            }
        });
    }
}

/// Rate limiting layer for use with axum.
#[derive(Clone)]
pub struct RateLimitLayer {
    state: Arc<RateLimitState>,
}

impl RateLimitLayer {
    /// Create a new rate limit layer with the given configuration.
    pub fn new(config: RateLimitConfig) -> Self {
        let state = Arc::new(RateLimitState::new(config));
        // Start cleanup task
        state.clone().spawn_cleanup_task();
        Self { state }
    }

    /// Get the rate limit state.
    pub fn state(&self) -> Arc<RateLimitState> {
        self.state.clone()
    }
}

/// Middleware function for rate limiting.
pub async fn rate_limit_middleware(
    State(state): State<Arc<RateLimitState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let ip = addr.ip();

    if !state.check(ip).await {
        tracing::warn!(
            ip = %ip,
            "Rate limit exceeded"
        );

        let response = ErrorResponse::new(
            "RATE_LIMIT_EXCEEDED",
            "Too many requests. Please slow down.",
            StatusCode::TOO_MANY_REQUESTS,
        );

        return (
            StatusCode::TOO_MANY_REQUESTS,
            [
                ("Retry-After", "1"),
                ("X-RateLimit-Limit", &state.config.requests_per_second.to_string()),
            ],
            Json(response),
        )
            .into_response();
    }

    next.run(request).await
}

/// Alternative middleware that doesn't require ConnectInfo (for testing).
///
/// Security note: IP extraction from X-Forwarded-For is only performed when
/// `trust_proxy_headers` is enabled in configuration. This should only be
/// enabled when behind a trusted reverse proxy.
pub async fn rate_limit_middleware_simple(
    State(state): State<Arc<RateLimitState>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    // Extract client IP address
    // WARNING: Only trust X-Forwarded-For when explicitly configured and behind a trusted proxy
    let ip = if state.config.trust_proxy_headers {
        // When behind a trusted proxy, use X-Forwarded-For
        // The proxy should strip/overwrite any client-provided X-Forwarded-For headers
        request
            .headers()
            .get("X-Forwarded-For")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or_else(|| {
                // Fallback: try X-Real-IP (used by nginx)
                request
                    .headers()
                    .get("X-Real-IP")
                    .and_then(|h| h.to_str().ok())
                    .and_then(|s| s.trim().parse().ok())
                    .unwrap_or(IpAddr::from([127, 0, 0, 1]))
            })
    } else {
        // Direct connection: use localhost as fallback since we can't get socket info
        // In production with direct connections, use rate_limit_middleware with ConnectInfo
        IpAddr::from([127, 0, 0, 1])
    };

    if !state.check(ip).await {
        tracing::warn!(
            ip = %ip,
            trusted_proxy = state.config.trust_proxy_headers,
            "Rate limit exceeded"
        );

        let response = ErrorResponse::new(
            "RATE_LIMIT_EXCEEDED",
            "Too many requests. Please slow down.",
            StatusCode::TOO_MANY_REQUESTS,
        );

        return (
            StatusCode::TOO_MANY_REQUESTS,
            [("Retry-After", "1")],
            Json(response),
        )
            .into_response();
    }

    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_rate_limit_allows_requests() {
        let config = RateLimitConfig {
            enabled: true,
            requests_per_second: 10,
            burst_size: 5,
            cleanup_interval_secs: 300,
            trust_proxy_headers: false,
        };
        let state = RateLimitState::new(config);
        let ip: IpAddr = "127.0.0.1".parse().unwrap();

        // First few requests should be allowed (burst)
        for _ in 0..5 {
            assert!(state.check(ip).await);
        }
    }

    #[tokio::test]
    async fn test_rate_limit_disabled() {
        let config = RateLimitConfig {
            enabled: false,
            requests_per_second: 1,
            burst_size: 1,
            cleanup_interval_secs: 300,
            trust_proxy_headers: false,
        };
        let state = RateLimitState::new(config);
        let ip: IpAddr = "127.0.0.1".parse().unwrap();

        // All requests should be allowed when disabled
        for _ in 0..100 {
            assert!(state.check(ip).await);
        }
    }

    #[tokio::test]
    async fn test_rate_limit_per_ip() {
        let config = RateLimitConfig {
            enabled: true,
            requests_per_second: 10,
            burst_size: 2,
            cleanup_interval_secs: 300,
            trust_proxy_headers: false,
        };
        let state = RateLimitState::new(config);

        let ip1: IpAddr = "192.168.1.1".parse().unwrap();
        let ip2: IpAddr = "192.168.1.2".parse().unwrap();

        // Both IPs should have their own limits
        assert!(state.check(ip1).await);
        assert!(state.check(ip1).await);
        assert!(state.check(ip2).await);
        assert!(state.check(ip2).await);
    }
}
