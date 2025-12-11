//! API layer module - HTTP request handling and routing.

pub mod dto;
pub mod error;
pub mod extractors;
pub mod handlers;
pub mod middleware;
pub mod openapi;
pub mod routes;
pub mod validation;

pub use middleware::{RateLimitConfig, RateLimitLayer, RateLimitState};
pub use routes::create_router;
pub use validation::*;
