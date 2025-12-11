//! Integration tests for streaming API endpoints.

mod common;

use axum::http::StatusCode;
use axum_test::TestServer;

use streaming_server_v1::api::create_router;

use common::TestFixture;

/// Helper to create a test server from fixture.
async fn test_server(fixture: &TestFixture) -> TestServer {
    let state = fixture.app_state().await;
    let app = create_router(state);
    TestServer::new(app).expect("Failed to create test server")
}

#[tokio::test]
async fn test_stream_video_not_found() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/stream/nonexistent-id").await;

    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_get_thumbnail_not_found() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/thumbnail/nonexistent-id").await;

    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_regenerate_thumbnail_not_found() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.post("/thumbnail/nonexistent-id/generate").await;

    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);
}
