//! Integration tests for error handling.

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
async fn test_error_response_format() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/api/videos/nonexistent").await;

    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);

    let body: Value = response.json();

    // Verify error response structure
    assert!(body["error"].is_object());
    assert!(body["error"]["code"].is_string());
    assert!(body["error"]["message"].is_string());
    assert!(body["error"]["status"].is_number());

    // Verify specific error details
    assert_eq!(body["error"]["status"], 404);
}

#[tokio::test]
async fn test_validation_error_response() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    // Try to update with an empty title (which should fail validation)
    let response = server
        .patch("/api/videos/some-id")
        .json(&json!({
            "title": ""
        }))
        .await;

    // Either validation error or not found
    let status = response.status_code();
    assert!(
        status == StatusCode::UNPROCESSABLE_ENTITY
            || status == StatusCode::BAD_REQUEST
            || status == StatusCode::NOT_FOUND
    );

    let body: Value = response.json();
    assert!(body["error"].is_object());
}

#[tokio::test]
async fn test_not_found_routes() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    // Non-existent route
    let response = server.get("/api/nonexistent-endpoint").await;
    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_method_not_allowed() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    // Try to use wrong HTTP method
    let response = server.delete("/api/videos").await;

    // Should be method not allowed or not found
    let status = response.status_code();
    assert!(
        status == StatusCode::METHOD_NOT_ALLOWED || status == StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn test_invalid_json_body() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    // Send invalid JSON
    let response = server
        .patch("/api/videos/some-id")
        .content_type("application/json")
        .bytes(axum::body::Bytes::from_static(b"{ invalid json }"))
        .await;

    // Should be bad request
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_request_id_header_present() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/health").await;

    assert_eq!(response.status_code(), StatusCode::OK);

    // Request ID should be in response headers
    let headers = response.headers();
    assert!(headers.contains_key("x-request-id"));
}

#[tokio::test]
async fn test_request_id_preserved() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let custom_request_id = "custom-request-id-12345";

    let response = server
        .get("/health")
        .add_header(
            axum::http::header::HeaderName::from_static("x-request-id"),
            axum::http::header::HeaderValue::from_static("custom-request-id-12345"),
        )
        .await;

    assert_eq!(response.status_code(), StatusCode::OK);

    // Custom request ID should be preserved
    let headers = response.headers();
    let request_id = headers.get("x-request-id").unwrap().to_str().unwrap();
    assert_eq!(request_id, custom_request_id);
}
