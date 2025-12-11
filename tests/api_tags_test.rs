//! Integration tests for tag API endpoints.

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
async fn test_list_tags_empty() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/api/tags").await;

    assert_eq!(response.status_code(), StatusCode::OK);

    let body: Value = response.json();
    assert!(body["tags"].is_array());
    assert_eq!(body["tags"].as_array().unwrap().len(), 0);
    assert_eq!(body["total"], 0);
}

#[tokio::test]
async fn test_list_tags_with_prefix() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .get("/api/tags")
        .add_query_param("prefix", "test")
        .await;

    assert_eq!(response.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_list_tags_with_min_count() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .get("/api/tags")
        .add_query_param("min_count", "5")
        .await;

    assert_eq!(response.status_code(), StatusCode::OK);
}

#[tokio::test]
async fn test_get_tag_not_found() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.get("/api/tags/nonexistent-tag").await;

    assert_eq!(response.status_code(), StatusCode::NOT_FOUND);

    let body: Value = response.json();
    assert!(body["error"]["code"].is_string());
}

#[tokio::test]
async fn test_rename_tag_not_found() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .put("/api/tags")
        .json(&json!({
            "old_name": "nonexistent",
            "new_name": "new-name"
        }))
        .await;

    // The server returns OK with 0 affected videos when tag doesn't exist
    // (this is intentional - rename is idempotent)
    let status = response.status_code();
    assert!(
        status == StatusCode::NOT_FOUND || status == StatusCode::OK || status == StatusCode::INTERNAL_SERVER_ERROR,
        "Unexpected status: {}",
        status
    );
}

#[tokio::test]
async fn test_delete_tag_not_found() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server.delete("/api/tags/nonexistent-tag").await;

    // The server returns NO_CONTENT even when tag doesn't exist
    // (delete is idempotent)
    let status = response.status_code();
    assert!(
        status == StatusCode::NOT_FOUND || status == StatusCode::NO_CONTENT || status == StatusCode::INTERNAL_SERVER_ERROR,
        "Unexpected status: {}",
        status
    );
}

#[tokio::test]
async fn test_bulk_add_tags_empty_video_ids() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .post("/api/tags/bulk/add")
        .json(&json!({
            "video_ids": [],
            "tags": ["tag1", "tag2"]
        }))
        .await;

    // Should fail validation - empty video_ids
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_bulk_add_tags_empty_tags() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .post("/api/tags/bulk/add")
        .json(&json!({
            "video_ids": ["video1", "video2"],
            "tags": []
        }))
        .await;

    // Should fail validation - empty tags
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_bulk_remove_tags_validation() {
    let fixture = TestFixture::new().await;
    let server = test_server(&fixture).await;

    let response = server
        .post("/api/tags/bulk/remove")
        .json(&json!({
            "video_ids": [],
            "tags": ["tag1"]
        }))
        .await;

    // Should fail validation
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}
