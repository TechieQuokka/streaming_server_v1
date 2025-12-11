//! Entry point for the VOD Streaming Server.

use std::fs;

use streaming_server_v1::{
    api::create_router,
    config::AppConfig,
    db,
    logging,
    AppState,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load configuration
    let config = AppConfig::load()?;

    // Initialize logging
    logging::init(&config.logging);

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "Starting VOD Streaming Server"
    );

    // Ensure data directories exist
    fs::create_dir_all(config.videos_path())?;
    fs::create_dir_all(config.thumbnails_path())?;
    fs::create_dir_all(&config.upload.temp_dir)?;

    tracing::debug!(
        videos_path = %config.videos_path().display(),
        thumbnails_path = %config.thumbnails_path().display(),
        "Data directories initialized"
    );

    // Initialize database
    let db_pool = db::init(&config.database.url).await?;
    tracing::info!("Database initialized");

    // Create application state with all services
    let state = AppState::new(config.clone(), db_pool).await?;
    tracing::info!("Application state initialized");

    // Create router
    let app = create_router(state);

    // Start server
    let addr = config.server_addr();
    tracing::info!(address = %addr, "Server listening");

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
