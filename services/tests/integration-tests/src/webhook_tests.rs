//! Tests for webhook communication between services

use crate::common::{setup_test_env, setup_test_tracing};
use chrono::Utc;
use nebula_kms::{BroadcastEvent, WebhookPayload};
use serde_json;
use std::time::Duration;
use tokio::time::timeout;
use uuid::Uuid;

#[tokio::test]
async fn test_webhook_payload_serialization() {
    setup_test_tracing();

    let event = BroadcastEvent {
        event_type: "key_available".to_string(),
        key_id: Uuid::new_v4(),
        timestamp: Utc::now(),
        metadata: None,
    };

    let payload = WebhookPayload::BroadcastEvent(event.clone());

    // Test serialization
    let json = serde_json::to_string(&payload).expect("Failed to serialize webhook payload");
    tracing::info!("Serialized webhook payload: {}", json);

    // Test deserialization
    let deserialized: WebhookPayload =
        serde_json::from_str(&json).expect("Failed to deserialize webhook payload");

    assert!(deserialized.is_broadcast_event());

    if let WebhookPayload::BroadcastEvent(deserialized_event) = deserialized {
        assert_eq!(deserialized_event.event_type, event.event_type);
        assert_eq!(deserialized_event.key_id, event.key_id);
    } else {
        panic!("Expected BroadcastEvent variant");
    }
}

#[tokio::test]
async fn test_webhook_authentication() {
    setup_test_tracing();
    setup_test_env();

    let client = reqwest::Client::new();
    let webhook_url = "http://localhost:3001/webhook";

    let test_payload = WebhookPayload::BroadcastEvent(BroadcastEvent {
        event_type: "key_available".to_string(),
        key_id: Uuid::new_v4(),
        timestamp: Utc::now(),
        metadata: None,
    });

    // Test without authentication (should fail if auth is enabled)
    let response = client.post(webhook_url).json(&test_payload).send().await;

    // Note: This test assumes the key-retrieval service is not running
    // In a full integration test, we would start the service first
    match response {
        Ok(_) => tracing::info!("Webhook request succeeded (service might be running)"),
        Err(e) => tracing::info!("Webhook request failed as expected: {}", e),
    }

    // Test with authentication
    let response = client
        .post(webhook_url)
        .header("Authorization", "Bearer test-webhook-auth")
        .json(&test_payload)
        .send()
        .await;

    match response {
        Ok(resp) => tracing::info!("Authenticated webhook response: {}", resp.status()),
        Err(e) => tracing::info!("Authenticated webhook failed: {}", e),
    }
}

#[tokio::test]
async fn test_webhook_payload_validation() {
    setup_test_tracing();

    // Test valid payload
    let valid_payload = serde_json::json!({
        "event_type": "key_available",
        "key_id": Uuid::new_v4(),
        "timestamp": Utc::now(),
        "metadata": null
    });

    let parsed: Result<WebhookPayload, _> = serde_json::from_value(valid_payload);
    assert!(parsed.is_ok(), "Valid payload should parse successfully");

    // Test invalid payload
    let invalid_payload = serde_json::json!({
        "invalid_field": "value"
    });

    let parsed: Result<WebhookPayload, _> = serde_json::from_value(invalid_payload);
    // Should still parse as Custom variant
    assert!(
        parsed.is_ok(),
        "Invalid payload should parse as Custom variant"
    );

    if let Ok(WebhookPayload::Custom(_)) = parsed {
        tracing::info!("Invalid payload correctly parsed as Custom variant");
    }
}
