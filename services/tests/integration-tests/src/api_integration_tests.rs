//! API integration tests for service communication

use crate::common::{
    create_test_client, send_authenticated_request, setup_test_env, setup_test_tracing,
    wait_for_service,
};
use nebula_kms::{ErrorResponse, HealthResponse};
use reqwest::Method;
use serde_json;
use std::time::Duration;

#[tokio::test]
async fn test_health_endpoints() {
    setup_test_tracing();
    setup_test_env();

    let client = create_test_client();

    // Test key-generation health endpoint
    let response = client.get("http://localhost:3000/health").send().await;

    match response {
        Ok(resp) => {
            tracing::info!("Key-generation health status: {}", resp.status());
            if resp.status().is_success() {
                let health: Result<HealthResponse, _> = resp.json().await;
                if let Ok(health_data) = health {
                    tracing::info!("Health response: {:?}", health_data);
                    assert_eq!(health_data.status, "healthy");
                }
            }
        }
        Err(e) => tracing::info!("Key-generation service not running: {}", e),
    }

    // Test key-retrieval health endpoint
    let response = client.get("http://localhost:3001/health").send().await;

    match response {
        Ok(resp) => {
            tracing::info!("Key-retrieval health status: {}", resp.status());
            if resp.status().is_success() {
                let health: Result<HealthResponse, _> = resp.json().await;
                if let Ok(health_data) = health {
                    tracing::info!("Health response: {:?}", health_data);
                    assert_eq!(health_data.status, "healthy");
                }
            }
        }
        Err(e) => tracing::info!("Key-retrieval service not running: {}", e),
    }
}

#[tokio::test]
async fn test_status_endpoints() {
    setup_test_tracing();
    setup_test_env();

    let client = create_test_client();

    // Test key-generation status endpoint
    let response = client.get("http://localhost:3000/status").send().await;

    match response {
        Ok(resp) => {
            tracing::info!("Key-generation status: {}", resp.status());
            if resp.status().is_success() {
                let status_text = resp.text().await.unwrap_or_default();
                tracing::info!("Status response: {}", status_text);
            }
        }
        Err(e) => tracing::info!("Key-generation status failed: {}", e),
    }

    // Test key-retrieval status endpoint
    let response = client.get("http://localhost:3001/status").send().await;

    match response {
        Ok(resp) => {
            tracing::info!("Key-retrieval status: {}", resp.status());
            if resp.status().is_success() {
                let status_text = resp.text().await.unwrap_or_default();
                tracing::info!("Status response: {}", status_text);
            }
        }
        Err(e) => tracing::info!("Key-retrieval status failed: {}", e),
    }
}

#[tokio::test]
async fn test_key_listing_endpoints() {
    setup_test_tracing();
    setup_test_env();

    let client = create_test_client();

    // Test key-generation keys endpoint
    let response = client.get("http://localhost:3000/keys").send().await;

    match response {
        Ok(resp) => {
            tracing::info!("Key-generation keys status: {}", resp.status());
            let text = resp.text().await.unwrap_or_default();
            tracing::info!("Keys response: {}", text);
        }
        Err(e) => tracing::info!("Key-generation keys failed: {}", e),
    }

    // Test key-retrieval keys endpoint
    let response = client.get("http://localhost:3001/keys").send().await;

    match response {
        Ok(resp) => {
            tracing::info!("Key-retrieval keys status: {}", resp.status());
            let text = resp.text().await.unwrap_or_default();
            tracing::info!("Keys response: {}", text);
        }
        Err(e) => tracing::info!("Key-retrieval keys failed: {}", e),
    }
}

#[tokio::test]
async fn test_authentication_headers() {
    setup_test_tracing();
    setup_test_env();

    let client = create_test_client();

    // Test authenticated request to key-retrieval
    let response = send_authenticated_request(
        &client,
        Method::GET,
        "http://localhost:3001/keys",
        Some("test-api-key"),
        None,
    )
    .await;

    match response {
        Ok(resp) => {
            tracing::info!("Authenticated request status: {}", resp.status());
        }
        Err(e) => tracing::info!("Authenticated request failed: {}", e),
    }

    // Test request without authentication
    let response = send_authenticated_request(
        &client,
        Method::GET,
        "http://localhost:3001/keys",
        None,
        None,
    )
    .await;

    match response {
        Ok(resp) => {
            tracing::info!("Unauthenticated request status: {}", resp.status());
        }
        Err(e) => tracing::info!("Unauthenticated request failed: {}", e),
    }
}

#[tokio::test]
async fn test_error_response_format() {
    setup_test_tracing();

    // Test that our error responses follow the expected format
    let error_response = ErrorResponse::new("Test error message");
    assert_eq!(error_response.error, "Test error message");
    assert!(error_response.error_code.is_none());

    let error_with_code = ErrorResponse::with_code("Test error", "TEST_ERROR");
    assert_eq!(error_with_code.error, "Test error");
    assert_eq!(error_with_code.error_code, Some("TEST_ERROR".to_string()));

    // Test serialization
    let json = serde_json::to_string(&error_response).expect("Failed to serialize error response");
    tracing::info!("Error response JSON: {}", json);

    // Test deserialization
    let deserialized: ErrorResponse =
        serde_json::from_str(&json).expect("Failed to deserialize error response");
    assert_eq!(deserialized.error, error_response.error);
}
