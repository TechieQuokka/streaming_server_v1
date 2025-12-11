# Rust VOD Streaming Server - Project Specification

## Project Overview

A personal/home media server for Video-on-Demand (VOD) streaming, built in Rust. Designed for simplicity, performance, and future extensibility.

### Vision
A lightweight, fast streaming server that serves your personal video collection with search and discovery capabilities, accessible via API for integration with any frontend or media player.

---

## Requirements Summary

| Aspect | Decision |
|--------|----------|
| **Use Case** | Personal/Home media server |
| **Deployment** | Single server/VPS |
| **Architecture** | API-only (headless) |
| **Video Quality** | Pass-through (original quality) |
| **Organization** | Flat list with tags |
| **Library Size** | Small (<100 videos) |
| **Ingestion** | API upload endpoint |
| **Future Needs** | External storage (S3/NAS) support |

---

## Core Features (MVP)

### 1. Video Upload & Storage
- **HTTP upload endpoint** for video files
- Support common formats: MP4, MKV, WebM, AVI, MOV
- Generate unique video IDs (UUID or ULID)
- Extract and store metadata (duration, resolution, codec, size)
- Generate thumbnail from video frame

### 2. Video Streaming
- **Progressive download** streaming (HTTP range requests)
- Proper MIME type detection
- Support seeking via byte-range requests
- CORS headers for cross-origin playback

### 3. Search & Discovery
- Full-text search on title, description, tags
- Filter by tags
- Sort by: date added, title, duration
- Pagination for video listings

### 4. Metadata Management
- Title, description, tags per video
- Auto-extracted technical metadata
- Thumbnail storage and serving
- CRUD operations via REST API

---

## Technical Architecture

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

---

## API Design

### Endpoints

```
Videos
------
POST   /api/videos              Upload new video (multipart/form-data)
GET    /api/videos              List videos (paginated, filterable)
GET    /api/videos/:id          Get video metadata
PATCH  /api/videos/:id          Update video metadata
DELETE /api/videos/:id          Delete video

Streaming
---------
GET    /stream/:id              Stream video file (supports range requests)
GET    /thumbnail/:id           Get video thumbnail

Search
------
GET    /api/search?q=...        Full-text search
GET    /api/tags                List all tags
GET    /api/videos?tag=...      Filter by tag

Health
------
GET    /health                  Server health check
GET    /api/stats               Library statistics
```

### Request/Response Examples

#### Upload Video
```http
POST /api/videos
Content-Type: multipart/form-data

file: <video_file>
title: "My Video Title"
description: "Optional description"
tags: ["tag1", "tag2"]
```

Response:
```json
{
  "id": "01HXYZ...",
  "title": "My Video Title",
  "status": "processing",
  "created_at": "2025-01-15T10:30:00Z"
}
```

#### List Videos
```http
GET /api/videos?page=1&limit=20&sort=created_at&order=desc
```

Response:
```json
{
  "videos": [
    {
      "id": "01HXYZ...",
      "title": "My Video",
      "duration_seconds": 3600,
      "resolution": "1920x1080",
      "size_bytes": 1073741824,
      "tags": ["movies", "action"],
      "thumbnail_url": "/thumbnail/01HXYZ...",
      "stream_url": "/stream/01HXYZ...",
      "created_at": "2025-01-15T10:30:00Z"
    }
  ],
  "total": 50,
  "page": 1,
  "limit": 20
}
```

---

## Data Models

### Video
```rust
struct Video {
    id: String,           // ULID
    title: String,
    description: Option<String>,
    tags: Vec<String>,

    // File info
    file_path: String,
    file_size: u64,
    mime_type: String,

    // Technical metadata
    duration_seconds: f64,
    width: u32,
    height: u32,
    codec: String,
    bitrate: u64,

    // Timestamps
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,

    // Status
    status: VideoStatus,  // Processing, Ready, Error
    thumbnail_path: Option<String>,
}
```

### Database Schema (SQLite)
```sql
CREATE TABLE videos (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT,
    file_path TEXT NOT NULL,
    file_size INTEGER NOT NULL,
    mime_type TEXT NOT NULL,
    duration_seconds REAL,
    width INTEGER,
    height INTEGER,
    codec TEXT,
    bitrate INTEGER,
    status TEXT NOT NULL DEFAULT 'processing',
    thumbnail_path TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE video_tags (
    video_id TEXT NOT NULL,
    tag TEXT NOT NULL,
    PRIMARY KEY (video_id, tag),
    FOREIGN KEY (video_id) REFERENCES videos(id) ON DELETE CASCADE
);

-- Full-text search
CREATE VIRTUAL TABLE videos_fts USING fts5(
    title,
    description,
    content='videos',
    content_rowid='rowid'
);

CREATE INDEX idx_videos_created_at ON videos(created_at);
CREATE INDEX idx_video_tags_tag ON video_tags(tag);
```

---

## Technology Stack

### Core
| Component | Technology | Rationale |
|-----------|------------|-----------|
| Language | Rust | Performance, safety, learning goal |
| Web Framework | Axum | Modern, tokio-native, good DX |
| Async Runtime | Tokio | Industry standard for async Rust |
| Database | SQLite + sqlx | Simple, embedded, async support |

### Supporting
| Component | Technology | Rationale |
|-----------|------------|-----------|
| Metadata Extraction | FFprobe (CLI) | Reliable, well-documented |
| Thumbnail Generation | FFmpeg (CLI) | Industry standard |
| ID Generation | ulid | Sortable, URL-safe |
| Serialization | serde + serde_json | De facto standard |
| Error Handling | thiserror + anyhow | Ergonomic errors |
| Logging | tracing | Structured, async-aware |
| Config | config-rs | Flexible configuration |

### Recommended Crates
```toml
[dependencies]
# Web framework
axum = "0.7"
tokio = { version = "1", features = ["full"] }
tower = "0.4"
tower-http = { version = "0.5", features = ["cors", "fs", "trace"] }

# Database
sqlx = { version = "0.7", features = ["runtime-tokio", "sqlite"] }

# Serialization
serde = { version = "1", features = ["derive"] }
serde_json = "1"

# Utilities
ulid = "1"
chrono = { version = "0.4", features = ["serde"] }
mime_guess = "2"

# Error handling
thiserror = "1"
anyhow = "1"

# Logging
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }

# Config
config = "0.14"
```

---

## Directory Structure

```
streaming_server_v1/
├── Cargo.toml
├── Cargo.lock
├── config/
│   ├── default.toml        # Default configuration
│   └── local.toml          # Local overrides (gitignored)
├── src/
│   ├── main.rs             # Entry point
│   ├── lib.rs              # Library root
│   ├── config.rs           # Configuration handling
│   ├── error.rs            # Error types
│   ├── api/
│   │   ├── mod.rs
│   │   ├── routes.rs       # Route definitions
│   │   ├── videos.rs       # Video endpoints
│   │   ├── streaming.rs    # Streaming endpoint
│   │   └── search.rs       # Search endpoints
│   ├── services/
│   │   ├── mod.rs
│   │   ├── video.rs        # Video business logic
│   │   ├── metadata.rs     # FFprobe integration
│   │   ├── thumbnail.rs    # Thumbnail generation
│   │   └── search.rs       # Search logic
│   ├── models/
│   │   ├── mod.rs
│   │   └── video.rs        # Video model
│   ├── db/
│   │   ├── mod.rs
│   │   ├── repository.rs   # Database operations
│   │   └── migrations/     # SQL migrations
│   └── storage/
│       ├── mod.rs
│       └── local.rs        # Local filesystem storage
├── data/                   # Runtime data (gitignored)
│   ├── videos/             # Video files
│   ├── thumbnails/         # Generated thumbnails
│   └── db.sqlite           # SQLite database
└── tests/
    └── integration/
```

---

## Configuration

```toml
# config/default.toml

[server]
host = "0.0.0.0"
port = 8080

[storage]
type = "local"
videos_dir = "./data/videos"
thumbnails_dir = "./data/thumbnails"

[database]
url = "sqlite:./data/db.sqlite?mode=rwc"

[upload]
max_file_size = 10737418240  # 10GB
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
```

---

## Implementation Phases

### Phase 1: Foundation (Week 1-2)
- [ ] Project setup with Cargo
- [ ] Basic Axum server with health endpoint
- [ ] SQLite database setup with migrations
- [ ] Configuration system
- [ ] Basic error handling and logging

### Phase 2: Core Video Operations (Week 3-4)
- [ ] Video upload endpoint (multipart)
- [ ] File storage service
- [ ] Video metadata extraction (FFprobe)
- [ ] Video listing and retrieval endpoints
- [ ] Video update and delete

### Phase 3: Streaming (Week 5)
- [ ] Progressive download with range requests
- [ ] CORS configuration
- [ ] Thumbnail generation service
- [ ] Thumbnail serving endpoint

### Phase 4: Search & Discovery (Week 6)
- [ ] Tag management
- [ ] Full-text search with SQLite FTS5
- [ ] Filtering and sorting
- [ ] Pagination

### Phase 5: Polish (Week 7-8)
- [ ] Comprehensive error handling
- [ ] Input validation
- [ ] API documentation
- [ ] Integration tests
- [ ] Docker deployment setup

---

## Future Extensibility

### Storage Abstraction (for S3 support)
```rust
#[async_trait]
pub trait StorageBackend: Send + Sync {
    async fn store(&self, id: &str, data: impl AsyncRead) -> Result<String>;
    async fn retrieve(&self, path: &str) -> Result<impl AsyncRead>;
    async fn delete(&self, path: &str) -> Result<()>;
    async fn exists(&self, path: &str) -> Result<bool>;
}

// Implementations
pub struct LocalStorage { ... }
pub struct S3Storage { ... }
```

### Transcoding (future HLS support)
```rust
pub struct TranscodeJob {
    video_id: String,
    variants: Vec<QualityVariant>,
    status: JobStatus,
}

pub struct QualityVariant {
    resolution: Resolution,  // 480p, 720p, 1080p
    bitrate: u64,
    codec: String,
}
```

---

## Non-Functional Requirements

### Performance Targets
- Video listing: <50ms response time
- Search: <100ms response time
- Upload: Handle files up to 10GB
- Concurrent streams: 10+ simultaneous viewers

### Security Considerations
- Input validation on all endpoints
- Path traversal prevention
- File type verification (not just extension)
- Rate limiting (future)

### Reliability
- Graceful error handling
- Transaction safety for database operations
- Proper cleanup of temp files on failure

---

## Development Environment

### Prerequisites
- Rust 1.75+ (latest stable)
- FFmpeg and FFprobe installed
- SQLite3 (optional, for CLI access)

### Quick Start
```bash
# Clone and setup
cd streaming_server_v1
cargo build

# Run with development settings
RUST_LOG=debug cargo run

# Run tests
cargo test
```

---

## Open Questions for Future Consideration

1. **Authentication**: Add JWT/session auth when multi-user needed?
2. **Transcoding**: When to add HLS support? CPU/GPU transcoding?
3. **CDN Integration**: How to handle cache invalidation?
4. **Monitoring**: Prometheus metrics? Health checks?
5. **Backup**: Database backup strategy for production?

---

*Generated by Claude - Interactive Requirements Discovery*
*Last Updated: 2025-01-15*
