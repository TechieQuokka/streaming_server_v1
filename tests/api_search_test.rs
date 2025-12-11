//! Integration tests for search API endpoints.

mod common;

use axum::http::StatusCode;
use axum_test::TestServer;
use serde_json::Value;

use streaming_server_v1::api::create_router;

use common::TestFixture;

/// Helper to create a test server from fixture.
async fn test_server(fixture: &TestFixture) -> TestServer {
    let state = fixture.app_state().await;
    let app = create_router(state);
    TestServer::new(app).expect("Failed to create test server")
}

#[tokio::test]
async fn test_search_empty_query() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .get("/api/search")
        .add_query_param("q", "")
        .await;

    // Empty query should return empty results, not an error
    assert_eq!(response.status_code(), StatusCode::OK);

    let body: Value = response.json();
    assert!(body.is_array());
}

#[tokio::test]
async fn test_search_no_results() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .get("/api/search")
        .add_query_param("q", "nonexistent video title xyz")
        .await;

    assert_eq!(response.status_code(), StatusCode::OK);

    let body: Value = response.json();
    assert!(body.is_array());
    assert_eq!(body.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_search_with_limit() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .get("/api/search")
        .add_query_param("q", "test")
        .add_query_param("limit", "5")
        .await;

    assert_eq!(response.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_search_special_characters() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    // Search with special characters should be handled gracefully
    let response = server
        .get("/api/search")
        .add_query_param("q", "test & video | (special)")
        .await;

    // Should not error, even with special chars
    assert!(response.status_code().is_success());
}
