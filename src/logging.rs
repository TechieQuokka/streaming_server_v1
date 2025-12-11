//! Logging setup using tracing.

use tracing_subscriber::{
    fmt,
    layer::SubscriberExt,
    util::SubscriberInitExt,
    EnvFilter,
};

use crate::config::LoggingConfig;

/// Initialize the tracing subscriber.
///
/// This sets up logging based on the provided configuration.
/// Supports "pretty" and "json" formats.
pub fn init(config: &LoggingConfig) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(&config.level));

    let subscriber = tracing_subscriber::registry().with(filter);

    match config.format.as_str() {
        "json" => {
            subscriber
                .with(fmt::layer().json())
                .init();
        }
        _ => {
            // Default to pretty format
            subscriber
                .with(fmt::layer().pretty())
                .init();
        }
    }

    tracing::info!(
        level = %config.level,
        format = %config.format,
        "Logging initialized"
    );
}

/// Initialize logging with default settings (for tests or quick setup).
pub fn init_default() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer())
        .init();
}
