# Rust VOD Streaming Server

A lightweight, high-performance personal/home media server for Video-on-Demand (VOD) streaming, built in Rust.

## Overview

This server provides a REST API for managing and streaming your personal video collection with search and discovery capabilities. Designed for simplicity, performance, and future extensibility.

### Key Features

- **Video Upload & Storage**: HTTP upload endpoint supporting MP4, MKV, WebM, AVI, MOV formats
- **Progressive Streaming**: HTTP range request support for efficient video playback with seeking
- **Full-Text Search**: Search across titles, descriptions, and tags using SQLite FTS5
- **Tag Management**: Organize videos with flexible tagging system
- **Auto Metadata Extraction**: Duration, resolution, codec info extracted via FFprobe
- **Thumbnail Generation**: Automatic thumbnail creation using FFmpeg
- **API Documentation**: Interactive Swagger UI at `/swagger-ui/`
- **Rate Limiting**: Configurable per-IP rate limiting with token bucket algorithm
- **Request Tracing**: Structured logging with request IDs for debugging

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      Rust VOD Server                        │
├─────────────────────────────────────────────────────────────┤
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐  │
│  │  REST API   │  │   Static    │  │   Background Jobs   │  │
│  │   (Axum)    │  │   Serving   │  │  (Thumbnail Gen)    │  │
│  └──────┬──────┘  └──────┬──────┘  └──────────┬──────────┘  │
│         │                │                     │             │
│  ┌──────┴────────────────┴─────────────────────┴──────────┐ │
│  │                    Service Layer                        │ │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐              │ │
│  │  │  Video   │  │  Search  │  │ Metadata │              │ │
│  │  │ Service  │  │ Service  │  │ Service  │              │ │
│  │  └────┬─────┘  └────┬─────┘  └────┬─────┘              │ │
│  └───────┼─────────────┼─────────────┼────────────────────┘ │
│          │             │             │                      │
│  ┌───────┴─────────────┴─────────────┴────────────────────┐ │
│  │                   Storage Layer                         │ │
│  │  ┌──────────────┐  ┌──────────────────────────────────┐│ │
│  │  │   SQLite     │  │      File Storage                ││ │
│  │  │  (Metadata)  │  │  (Videos, Thumbnails)            ││ │
│  │  └──────────────┘  └──────────────────────────────────┘│ │
│  └────────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
```

## Prerequisites

- **Rust**: 1.85+ (latest stable with Edition 2024)
- **FFmpeg & FFprobe**: Required for metadata extraction and thumbnail generation
- **SQLite3**: Bundled (via `libsqlite3-sys`)

### Installing FFmpeg

**Windows (Chocolatey):**
```powershell
choco install ffmpeg
```

**Windows (Scoop):**
```powershell
scoop install ffmpeg
```

**macOS (Homebrew):**
```bash
brew install ffmpeg
```

**Ubuntu/Debian:**
```bash
sudo apt update
sudo apt install ffmpeg
```

**Verify installation:**
```bash
ffmpeg -version
ffprobe -version
```

## Quick Start

### 1. Clone and Build

```bash
cd streaming_server_v1
cargo build --release
```

### 2. Configuration

The server uses a layered configuration system. Copy and customize the default config:

```bash
# Default configuration is in config/default.toml
# Create local overrides (gitignored):
cp config/default.toml config/local.toml
```

**Default Configuration (`config/default.toml`):**

```toml
[server]
host = "0.0.0.0"
port = 8080

[storage]
type = "local"
base_path = "./data"
videos_dir = "videos"
thumbnails_dir = "thumbnails"

[database]
url = "sqlite:./data/db.sqlite?mode=rwc"

[upload]
max_file_size = 10737418240  # 10GB in bytes
allowed_extensions = ["mp4", "mkv", "webm", "avi", "mov"]
temp_dir = "./data/temp"

[ffmpeg]
ffprobe_path = "ffprobe"
ffmpeg_path = "ffmpeg"
thumbnail_time = "00:00:05"  # Extract thumbnail at 5 seconds
thumbnail_width = 320

[logging]
level = "info"
format = "pretty"  # or "json"

[rate_limit]
enabled = true
requests_per_second = 100
burst_size = 50
cleanup_interval_secs = 300
```

### 3. Run the Server

```bash
# Development mode with debug logging
RUST_LOG=debug cargo run

# Production mode
cargo run --release
```

The server will:
1. Create required data directories (`./data/videos`, `./data/thumbnails`, `./data/temp`)
2. Initialize the SQLite database with migrations
3. Start listening on the configured address (default: `http://0.0.0.0:8080`)

### 4. Verify Installation

```bash
# Health check
curl http://localhost:8080/health

# View API documentation
open http://localhost:8080/swagger-ui/
```

## API Reference

### Videos

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/api/videos` | Upload new video (multipart/form-data) |
| `GET` | `/api/videos` | List videos (paginated, filterable) |
| `GET` | `/api/videos/{id}` | Get video metadata |
| `PATCH` | `/api/videos/{id}` | Update video metadata |
| `DELETE` | `/api/videos/{id}` | Delete video |

### Streaming

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/stream/{id}` | Stream video file (supports range requests) |
| `GET` | `/thumbnail/{id}` | Get video thumbnail |
| `POST` | `/thumbnail/{id}/generate` | Regenerate thumbnail |

### Search & Tags

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/api/search?q=...` | Full-text search |
| `GET` | `/api/tags` | List all tags with counts |
| `GET` | `/api/tags/{name}` | Get tag details |
| `PUT` | `/api/tags` | Rename a tag |
| `DELETE` | `/api/tags/{name}` | Delete a tag |
| `POST` | `/api/tags/bulk/add` | Add tags to multiple videos |
| `POST` | `/api/tags/bulk/remove` | Remove tags from multiple videos |

### System

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/health` | Server health check |
| `GET` | `/api/stats` | Library statistics |

## Usage Examples

### Upload a Video

```bash
curl -X POST http://localhost:8080/api/videos \
  -F "file=@/path/to/video.mp4" \
  -F "title=My Video Title" \
  -F "description=Optional description" \
  -F "tags=movies,action"
```

**Response:**
```json
{
  "id": "01HXYZ...",
  "title": "My Video Title",
  "status": "processing",
  "created_at": "2025-01-15T10:30:00Z"
}
```

### List Videos with Pagination

```bash
curl "http://localhost:8080/api/videos?page=1&limit=20&sort=created_at&order=desc"
```

**Response:**
```json
{
  "data": [
    {
      "id": "01HXYZ...",
      "title": "My Video",
      "duration_seconds": 3600,
      "resolution": "1920x1080",
      "size_bytes": 1073741824,
      "tags": ["movies", "action"],
      "thumbnail_url": "/thumbnail/01HXYZ...",
      "stream_url": "/stream/01HXYZ...",
      "status": "ready",
      "created_at": "2025-01-15T10:30:00Z"
    }
  ],
  "total": 50,
  "page": 1,
  "limit": 20,
  "total_pages": 3
}
```

### Search Videos

```bash
curl "http://localhost:8080/api/search?q=action&limit=10"
```

### Filter by Tag

```bash
curl "http://localhost:8080/api/videos?tag=movies"
```

### Stream a Video

```bash
# Progressive download with range support
curl -H "Range: bytes=0-1048575" http://localhost:8080/stream/01HXYZ...
```

### Update Video Metadata

```bash
curl -X PATCH http://localhost:8080/api/videos/01HXYZ... \
  -H "Content-Type: application/json" \
  -d '{"title": "New Title", "tags": ["updated", "tags"]}'
```

## Project Structure

```
streaming_server_v1/
├── Cargo.toml              # Dependencies and project metadata
├── config/
│   ├── default.toml        # Default configuration
│   └── local.toml          # Local overrides (gitignored)
├── migrations/
│   └── 001_initial.sql     # Database schema
├── src/
│   ├── main.rs             # Entry point
│   ├── lib.rs              # Library root
│   ├── config.rs           # Configuration handling
│   ├── error.rs            # Error types
│   ├── state.rs            # Application state
│   ├── logging.rs          # Logging setup
│   ├── api/
│   │   ├── mod.rs
│   │   ├── routes.rs       # Route definitions
│   │   ├── error.rs        # API error types
│   │   ├── openapi.rs      # Swagger documentation
│   │   ├── validation.rs   # Input validation
│   │   ├── dto/            # Data Transfer Objects
│   │   ├── handlers/       # Request handlers
│   │   ├── extractors/     # Custom extractors
│   │   └── middleware/     # Rate limiting, request ID
│   ├── services/
│   │   ├── mod.rs          # Service traits
│   │   ├── video.rs        # Video business logic
│   │   ├── metadata.rs     # FFprobe integration
│   │   ├── thumbnail.rs    # Thumbnail generation
│   │   └── error.rs        # Service errors
│   ├── storage/
│   │   ├── mod.rs          # Storage traits
│   │   ├── file/           # Filesystem storage
│   │   ├── repository/     # Database operations
│   │   └── error.rs        # Storage errors
│   ├── models/
│   │   ├── mod.rs
│   │   └── video.rs        # Video model
│   └── db/
│       └── mod.rs          # Database initialization
├── tests/
│   ├── common/             # Test utilities
│   ├── api_videos_test.rs
│   ├── api_search_test.rs
│   ├── api_streaming_test.rs
│   ├── api_tags_test.rs
│   └── error_handling_test.rs
└── data/                   # Runtime data (gitignored)
    ├── videos/             # Video files
    ├── thumbnails/         # Generated thumbnails
    ├── temp/               # Temporary upload files
    └── db.sqlite           # SQLite database
```

## Development

### Running Tests

```bash
# Run all tests
cargo test

# Run with output
cargo test -- --nocapture

# Run specific test
cargo test api_videos
```

### Building Documentation

```bash
cargo doc --open
```

### Logging Levels

Control logging via `RUST_LOG` environment variable:

```bash
# All debug logs
RUST_LOG=debug cargo run

# Only warnings and errors
RUST_LOG=warn cargo run

# Module-specific
RUST_LOG=streaming_server_v1=debug,sqlx=info cargo run
```

## Technology Stack

| Component | Technology | Purpose |
|-----------|------------|---------|
| Language | Rust 1.85+ | Performance, safety |
| Web Framework | Axum 0.8 | Async HTTP handling |
| Async Runtime | Tokio | Async I/O |
| Database | SQLite + sqlx | Embedded database |
| Metadata | FFprobe | Video metadata extraction |
| Thumbnails | FFmpeg | Thumbnail generation |
| Documentation | utoipa + Swagger UI | API documentation |
| Serialization | serde + serde_json | JSON handling |
| Logging | tracing | Structured logging |
| Rate Limiting | governor | Token bucket rate limiting |

## Performance Targets

| Metric | Target |
|--------|--------|
| Video listing | <50ms response time |
| Search | <100ms response time |
| Upload | Handle files up to 10GB |
| Concurrent streams | 10+ simultaneous viewers |

## Security Considerations

- **Input Validation**: All endpoints validate inputs
- **Path Traversal Prevention**: Storage layer validates file paths
- **File Type Verification**: Magic byte verification (not just extension)
- **Rate Limiting**: Per-IP rate limiting prevents abuse
- **CORS**: Configurable cross-origin resource sharing

## Future Extensibility

The architecture supports future enhancements:

- **S3 Storage**: Storage trait abstraction allows swapping backends
- **HLS Transcoding**: Service layer can accommodate transcoding jobs
- **Authentication**: Middleware layer ready for JWT/session auth
- **CDN Integration**: Streaming routes can proxy through CDN

## Troubleshooting

### FFmpeg Not Found

Ensure FFmpeg is installed and in your PATH:
```bash
which ffmpeg ffprobe  # Unix
where ffmpeg ffprobe  # Windows
```

Or configure explicit paths in `config/local.toml`:
```toml
[ffmpeg]
ffprobe_path = "/usr/local/bin/ffprobe"
ffmpeg_path = "/usr/local/bin/ffmpeg"
```

### Database Locked

If you see "database is locked" errors, ensure no other process is accessing the database, or increase SQLite's busy timeout.

### Upload Timeout

For large files, the default 5-minute timeout may be insufficient. The server handles this, but ensure your HTTP client doesn't timeout prematurely.

### Port Already in Use

Change the port in configuration:
```toml
[server]
port = 8081
```

## License

MIT License - see LICENSE file for details.

---

*Built with Rust for performance and reliability.*
