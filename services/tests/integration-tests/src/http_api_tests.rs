//! HTTP API integration tests using real key-generation service
//!
//! These tests start an actual key-generation service and test real
//! service-to-service communication via HTTP API + webhooks.

use crate::common::{
    create_test_retrieval_service, setup_test_tracing, start_test_key_generation_service,
    start_test_key_generation_service_with_capacity,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;
use wiremock::{
    matchers::{method, path},
    Mock, MockServer, Request, ResponseTemplate,
};

#[tokio::test]
async fn test_key_generation_to_retrieval_integration() {
    setup_test_tracing();
    tracing::info!("Starting test_key_generation_to_retrieval_integration");

    // 1. Start mock webhook server to receive key generation notifications
    let mock_webhook = MockServer::start().await;
    let received_notifications = Arc::new(Mutex::new(Vec::<serde_json::Value>::new()));
    let notif_clone = received_notifications.clone();

    // Health check endpoint (responds to HEAD)
    Mock::given(method("HEAD"))
        .and(path("/webhook"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&mock_webhook)
        .await;

    // Webhook notification endpoint (responds to POST)
    Mock::given(method("POST"))
        .and(path("/webhook"))
        .respond_with(move |req: &Request| {
            let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            tracing::info!("Webhook received notification: {:?}", body);
            notif_clone.lock().unwrap().push(body);
            ResponseTemplate::new(200)
        })
        .mount(&mock_webhook)
        .await;

    tracing::info!("Mock webhook server started at: {}", mock_webhook.uri());

    // 2. Start real key-generation service with webhook + LRU cache
    let webhook_url = format!("{}/webhook", mock_webhook.uri());
    let (mut service, gen_port) = start_test_key_generation_service(webhook_url)
        .await
        .expect("Failed to start key-generation service");

    tracing::info!("Key-generation service started on port {}", gen_port);

    // 3. Wait for initial key generation (service auto-generates on startup)
    tokio::time::sleep(Duration::from_millis(500)).await;

    // 4. Extract key ID from webhook payload
    let key_id = {
        let notifications = received_notifications.lock().unwrap();
        assert!(
            !notifications.is_empty(),
            "Should receive at least 1 webhook notification from initial key generation"
        );

        let key_notification = &notifications[0]; // Use the first generated key
        let key_id = key_notification["keyId"]
            .as_str()
            .expect("Notification should have keyId")
            .to_string();

        tracing::info!("Received key ID from webhook: {}", key_id);
        key_id
    };

    // 6. Use key-retrieval service to fetch key from generation API
    let retrieval_service = create_test_retrieval_service(gen_port);

    tracing::info!("Fetching key {} from generation service...", key_id);
    let result = retrieval_service.fetch_encrypted_key(&key_id).await;

    // 7. Verify the fetch succeeded
    assert!(
        result.is_ok(),
        "Expected successful key fetch, got error: {:?}",
        result.err()
    );

    let encrypted_key = result.unwrap();
    tracing::info!("Successfully fetched key: {:?}", encrypted_key.metadata.id);

    // 8. Verify the key data matches
    assert_eq!(encrypted_key.metadata.id, key_id);
    // Using mock adapter, so algorithm is "aes256-lit-mock"
    assert_eq!(encrypted_key.algorithm, "aes256-lit-mock");
    assert_eq!(encrypted_key.metadata.chain, "baseSepolia");
    assert!(
        !encrypted_key.access_control_conditions.is_empty(),
        "Should have access control conditions"
    );
    assert!(
        !encrypted_key.encrypted_data.is_empty(),
        "Should have encrypted data"
    );

    // 9. Cleanup
    service
        .stop()
        .await
        .expect("Failed to stop key-generation service");

    tracing::info!("Test completed successfully");
}

#[tokio::test]
async fn test_lru_cache_eviction_and_edge_cases() {
    setup_test_tracing();
    tracing::info!("Starting test_lru_cache_eviction_and_edge_cases");

    // 1. Start mock webhook server
    let mock_webhook = MockServer::start().await;
    let received_notifications = Arc::new(Mutex::new(Vec::<serde_json::Value>::new()));
    let notif_clone = received_notifications.clone();

    // Health check endpoint (responds to HEAD)
    Mock::given(method("HEAD"))
        .and(path("/webhook"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&mock_webhook)
        .await;

    // Webhook notification endpoint (responds to POST)
    Mock::given(method("POST"))
        .and(path("/webhook"))
        .respond_with(move |req: &Request| {
            let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            tracing::info!("Webhook received notification: {:?}", body["keyId"]);
            notif_clone.lock().unwrap().push(body);
            ResponseTemplate::new(200)
        })
        .mount(&mock_webhook)
        .await;

    // 2. Start service with SMALL cache (capacity: 2)
    let webhook_url = format!("{}/webhook", mock_webhook.uri());
    let (mut service, gen_port) = start_test_key_generation_service_with_capacity(webhook_url, 2)
        .await
        .expect("Failed to start key-generation service");

    tracing::info!(
        "Key-generation service started on port {} with cache capacity 2",
        gen_port
    );

    // 3. Wait for initial key generation, then trigger 2 more manually
    tokio::time::sleep(Duration::from_millis(500)).await;

    let client = reqwest::Client::new();
    let generate_url = format!("http://127.0.0.1:{}/admin/generate", gen_port);

    // Trigger second key generation
    tracing::info!("Triggering second key generation");
    let resp = client.post(&generate_url).send().await.unwrap();
    assert!(resp.status().is_success(), "Second key generation failed");
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Trigger third key generation
    tracing::info!("Triggering third key generation");
    let resp = client.post(&generate_url).send().await.unwrap();
    assert!(resp.status().is_success(), "Third key generation failed");
    tokio::time::sleep(Duration::from_millis(500)).await;

    // 4. Extract key IDs from webhook notifications
    let notifications = received_notifications.lock().unwrap();
    assert_eq!(
        notifications.len(),
        3,
        "Should receive 3 webhook notifications"
    );

    let key_id_1 = notifications[0]["keyId"].as_str().unwrap().to_string();
    let key_id_2 = notifications[1]["keyId"].as_str().unwrap().to_string();
    let key_id_3 = notifications[2]["keyId"].as_str().unwrap().to_string();

    tracing::info!("Generated keys: {}, {}, {}", key_id_1, key_id_2, key_id_3);
    drop(notifications);

    let retrieval_service = create_test_retrieval_service(gen_port);

    // 5. First key should be evicted (LRU with capacity 2)
    tracing::info!("Testing LRU eviction - fetching first key (should be evicted)");
    let result_1 = retrieval_service.fetch_encrypted_key(&key_id_1).await;
    assert!(
        result_1.is_err(),
        "First key should be evicted from cache (capacity 2, generated 3 keys)"
    );
    tracing::info!("✓ First key correctly evicted");

    // 6. Second and third keys should still be in cache
    tracing::info!("Fetching second key (should be in cache)");
    let result_2 = retrieval_service.fetch_encrypted_key(&key_id_2).await;
    assert!(
        result_2.is_ok(),
        "Second key should still be in cache: {:?}",
        result_2.err()
    );
    tracing::info!("✓ Second key found in cache");

    tracing::info!("Fetching third key (should be in cache)");
    let result_3 = retrieval_service.fetch_encrypted_key(&key_id_3).await;
    assert!(
        result_3.is_ok(),
        "Third key should still be in cache: {:?}",
        result_3.err()
    );
    tracing::info!("✓ Third key found in cache");

    // 7. Test fetching non-existent key
    let fake_key_id = Uuid::new_v4().to_string();
    tracing::info!("Fetching non-existent key {}", fake_key_id);
    let result_fake = retrieval_service.fetch_encrypted_key(&fake_key_id).await;
    assert!(
        result_fake.is_err(),
        "Should fail for non-existent key (404)"
    );
    tracing::info!("✓ Non-existent key correctly returned error");

    // 8. Verify all webhooks were sent despite cache eviction
    let final_notifications = received_notifications.lock().unwrap();
    assert_eq!(
        final_notifications.len(),
        3,
        "All webhook notifications should be sent even when cache evicts keys"
    );
    tracing::info!("✓ All webhook notifications were sent");

    // 9. Cleanup
    service
        .stop()
        .await
        .expect("Failed to stop key-generation service");

    tracing::info!("Test completed successfully");
}
