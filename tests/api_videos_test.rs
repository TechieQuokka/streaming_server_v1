//! Integration tests for video API endpoints.

mod common;

use axum::http::StatusCode;
use axum_test::TestServer;
use serde_json::{json, Value};

use streaming_server_v1::api::create_router;

use common::TestFixture;

/// Helper to create a test server from fixture.
async fn test_server(fixture: &TestFixture) -> TestServer {
    let state = fixture.app_state().await;
    let app = create_router(state);
    TestServer::new(app).expect("Failed to create test server")
}

#[tokio::test]
async fn test_health_check() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/health").await;

    assert_eq!(response.status_code(), StatusCode::OK);

    let body: Value = response.json();
    assert_eq!(body["status"], "ok");
    assert!(body["version"].is_string());
}

#[tokio::test]
async fn test_list_videos_empty() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/api/videos").await;

    assert_eq!(response.status_code(), StatusCode::OK);

    let body: Value = response.json();
    assert_eq!(body["data"], json!([]));
    assert_eq!(body["total"], 0);
    assert_eq!(body["page"], 1);
    assert_eq!(body["limit"], 20);
    assert_eq!(body["total_pages"], 0);
}

#[tokio::test]
async fn test_list_videos_with_pagination() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .get("/api/videos")
        .add_query_param("page", "2")
        .add_query_param("limit", "10")
        .await;

    assert_eq!(response.status_code(), StatusCode::OK);

    let body: Value = response.json();
    assert_eq!(body["page"], 2);
    assert_eq!(body["limit"], 10);
}

#[tokio::test]
async fn test_list_videos_with_sort() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .get("/api/videos")
        .add_query_param("sort", "title")
        .add_query_param("order", "asc")
        .await;

    assert_eq!(response.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_get_video_not_found() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/api/videos/nonexistent-id").await;

    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);

    let body: Value = response.json();
    assert!(body["error"]["code"].is_string());
    assert!(body["error"]["message"].is_string());
}

#[tokio::test]
async fn test_update_video_not_found() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .patch("/api/videos/nonexistent-id")
        .json(&json!({
            "title": "New Title"
        }))
        .await;

    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_delete_video_not_found() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.delete("/api/videos/nonexistent-id").await;

    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_stats_empty_library() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/api/stats").await;

    assert_eq!(response.status_code(), StatusCode::OK);

    let body: Value = response.json();
    assert_eq!(body["total_videos"], 0);
    assert_eq!(body["total_size_bytes"], 0);
    assert_eq!(body["total_duration_seconds"], 0.0);
    assert_eq!(body["total_tags"], 0);
}
