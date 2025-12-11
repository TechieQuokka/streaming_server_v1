# =============================================================================
# VOD Streaming Server - Multi-stage Docker Build
# =============================================================================
#
# This Dockerfile uses multi-stage builds to create a minimal production image.
# The final image is based on Debian slim and includes FFmpeg for video processing.
#
# Build: docker build -t vod-streaming-server .
# Run:   docker run -p 8080:8080 -v ./data:/app/data vod-streaming-server
# =============================================================================

# -----------------------------------------------------------------------------
# Stage 1: Build Environment
# -----------------------------------------------------------------------------
FROM rust:1.85-bookworm AS builder

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Create app directory
WORKDIR /app

# Copy cargo files first for dependency caching
COPY Cargo.toml Cargo.lock ./

# Create a dummy main.rs to build dependencies
RUN mkdir -p src && \
    echo 'fn main() { println!("Dummy build"); }' > src/main.rs

# Build dependencies only (this layer will be cached)
RUN cargo build --release && rm -rf src

# Copy the actual source code
COPY src ./src
COPY config ./config
COPY migrations ./migrations

# Touch main.rs to force rebuild of actual code (not just dependencies)
RUN touch src/main.rs

# Build the application
RUN cargo build --release

# -----------------------------------------------------------------------------
# Stage 2: Runtime Environment
# -----------------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

# Install runtime dependencies
# - FFmpeg for video processing (metadata extraction, thumbnail generation)
# - ca-certificates for HTTPS
# - sqlite3 for database access (optional, for debugging)
RUN apt-get update && apt-get install -y \
    ffmpeg \
    ca-certificates \
    sqlite3 \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user for security
RUN groupadd -r vod && useradd -r -g vod vod

# Create app directories
WORKDIR /app
RUN mkdir -p data/videos data/thumbnails data/temp config && \
    chown -R vod:vod /app

# Copy the binary from builder
COPY --from=builder /app/target/release/streaming_server_v1 /app/vod-server

# Copy configuration files
COPY --from=builder /app/config /app/config

# Copy migrations
COPY --from=builder /app/migrations /app/migrations

# Set ownership
RUN chown -R vod:vod /app

# Switch to non-root user
USER vod

# Environment variables (can be overridden at runtime)
ENV RUST_LOG=info
ENV APP_SERVER__HOST=0.0.0.0
ENV APP_SERVER__PORT=8080
ENV APP_DATABASE__URL=sqlite:/app/data/db.sqlite?mode=rwc
ENV APP_STORAGE__BASE_PATH=/app/data
ENV APP_UPLOAD__TEMP_DIR=/app/data/temp

# Expose port
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

# Run the server
CMD ["/app/vod-server"]
