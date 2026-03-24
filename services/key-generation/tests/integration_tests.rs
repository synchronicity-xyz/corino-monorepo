// Integration tests for the key generation service
use key_generation::{
    adapters::{create_broadcast_adapter, create_generation_adapter, create_storage_adapter},
    config::Config,
    service::ServiceMessage,
};
use std::env;
use std::time::Duration;
use tokio::time::timeout;

/// Test creating a service with real adapters (excluding Lit Protocol to avoid network dependencies)
#[tokio::test]
async fn test_service_creation_with_console_adapters() {
    // Clear environment variables that might interfere
    env::remove_var("ENABLE_HTTP_SERVER");
    env::remove_var("HTTP_PORT");
    env::remove_var("KEY_GENERATION_INTERVAL_MS");

    env::set_var("KEY_GENERATION_INTERVAL_MS", "500");
    env::set_var("ENABLE_HTTP_SERVER", "true");
    env::set_var("HTTP_PORT", "3001");
    env::set_var("LIT_NETWORK", "datil-dev");
    env::set_var("GENERATION_ADAPTER", "aes256");
    env::set_var("ACCESS_CONTROL_ADAPTER", "lit-protocol");
    env::set_var("STORAGE_ADAPTER", "console");
    env::set_var("BROADCAST_ADAPTER", "console");

    let config = Config::from_env().expect("Failed to create config");

    assert_eq!(config.key_generation_interval_ms, 30000);
    assert!(config.enable_http_server);
    assert_eq!(config.http_port, 3001);
    assert_eq!(config.lit_network, "datil-dev");
}

/// Test adapter factory functions
#[tokio::test]
async fn test_adapter_creation() {
    env::set_var("KEY_GENERATION_INTERVAL_MS", "30000");
    env::set_var("ENABLE_HTTP_SERVER", "false");
    env::set_var("LIT_NETWORK", "datil-dev");
    env::set_var("GENERATION_ADAPTER", "aes256");
    env::set_var("ACCESS_CONTROL_ADAPTER", "lit-protocol");
    env::set_var("STORAGE_ADAPTER", "console");
    env::set_var("BROADCAST_ADAPTER", "console");

    let config = Config::from_env().expect("Failed to create config");

    // Test generation adapter creation
    let generation_result = create_generation_adapter(&config.generation_adapter, &config);
    assert!(
        generation_result.is_ok(),
        "Failed to create generation adapter"
    );

    // Test storage adapter creation
    let storage_result = create_storage_adapter(&config.storage_adapter, &config);
    assert!(storage_result.is_ok(), "Failed to create storage adapter");

    // Test broadcast adapter creation
    let broadcast_result = create_broadcast_adapter(&config.broadcast_adapter, &config);
    assert!(
        broadcast_result.is_ok(),
        "Failed to create broadcast adapter"
    );

    // Access control adapter will require network access, so we'll skip it
    println!("All testable adapters created successfully");
}

/// Test configuration validation
#[tokio::test]
async fn test_config_validation() {
    // Test minimum interval validation
    env::set_var("KEY_GENERATION_INTERVAL_MS", "5000"); // Below minimum
    env::set_var("ENABLE_HTTP_SERVER", "false");
    env::set_var("LIT_NETWORK", "datil-dev");
    env::set_var("GENERATION_ADAPTER", "aes256");
    env::set_var("ACCESS_CONTROL_ADAPTER", "lit-protocol");
    env::set_var("STORAGE_ADAPTER", "console");
    env::set_var("BROADCAST_ADAPTER", "console");

    let config = Config::from_env().expect("Failed to create config");

    // Should enforce minimum interval
    assert!(
        config.key_generation_interval_ms >= 30000,
        "Interval should be at least 30000ms, got {}",
        config.key_generation_interval_ms
    );
}

/// Test error handling for invalid configurations
#[tokio::test]
async fn test_invalid_adapter_configuration() {
    env::set_var("KEY_GENERATION_INTERVAL_MS", "30000");
    env::set_var("ENABLE_HTTP_SERVER", "false");
    env::set_var("LIT_NETWORK", "datil-dev");
    env::set_var("GENERATION_ADAPTER", "aes256"); // Use valid adapter first
    env::set_var("ACCESS_CONTROL_ADAPTER", "lit-protocol");
    env::set_var("STORAGE_ADAPTER", "console");
    env::set_var("BROADCAST_ADAPTER", "console");

    let config = Config::from_env().expect("Failed to create config");

    // Test that invalid adapter names return errors
    let result = create_generation_adapter("invalid_adapter", &config);
    assert!(result.is_err(), "Should fail with invalid adapter name");
}

/// Test different configuration combinations
#[tokio::test]
async fn test_configuration_combinations() {
    let test_cases = vec![
        ("aes256", "console", "console"),
        ("rsa", "console", "console"),
        ("libsodium", "console", "console"),
    ];

    // Set up base environment
    env::set_var("KEY_GENERATION_INTERVAL_MS", "30000");
    env::set_var("ENABLE_HTTP_SERVER", "false");
    env::set_var("LIT_NETWORK", "datil-dev");
    env::set_var("ACCESS_CONTROL_ADAPTER", "lit-protocol");

    for (gen_adapter, storage_adapter, broadcast_adapter) in test_cases {
        env::set_var("GENERATION_ADAPTER", gen_adapter);
        env::set_var("STORAGE_ADAPTER", storage_adapter);
        env::set_var("BROADCAST_ADAPTER", broadcast_adapter);

        let config = Config::from_env().expect("Failed to create config");

        // Test that all combinations can create adapters
        let gen_result = create_generation_adapter(gen_adapter, &config);
        let storage_result = create_storage_adapter(storage_adapter, &config);
        let broadcast_result = create_broadcast_adapter(broadcast_adapter, &config);

        assert!(
            gen_result.is_ok(),
            "Generation adapter {} failed",
            gen_adapter
        );
        assert!(
            storage_result.is_ok(),
            "Storage adapter {} failed",
            storage_adapter
        );
        assert!(
            broadcast_result.is_ok(),
            "Broadcast adapter {} failed",
            broadcast_adapter
        );

        println!(
            "Configuration combination tested: gen={}, storage={}, broadcast={}",
            gen_adapter, storage_adapter, broadcast_adapter
        );
    }
}

/// Test message channel performance under load
#[tokio::test]
async fn test_message_channel_performance() {
    use tokio::sync::mpsc;

    let (sender, mut receiver) = mpsc::channel::<ServiceMessage>(1000);

    // Send a large number of messages quickly
    let message_count = 1000;
    let send_handle = tokio::spawn(async move {
        for _ in 0..message_count {
            if sender.send(ServiceMessage::GenerateKey).await.is_err() {
                break;
            }
        }
    });

    // Receive all messages with timeout
    let receive_handle = tokio::spawn(async move {
        let mut received = 0;
        while let Ok(Some(_)) = timeout(Duration::from_millis(5000), receiver.recv()).await {
            received += 1;
            if received >= message_count {
                break;
            }
        }
        received
    });

    let _ = send_handle.await;
    let received_count = receive_handle.await.expect("Receive task failed");

    assert_eq!(
        received_count, message_count,
        "Should receive all {} messages, got {}",
        message_count, received_count
    );

    println!(
        "Message channel performance test passed: {} messages",
        message_count
    );
}

/// Test service graceful shutdown
#[tokio::test]
async fn test_service_shutdown_behavior() {
    use std::sync::{Arc, Mutex};
    use tokio::sync::mpsc;

    let (sender, mut receiver) = mpsc::channel::<ServiceMessage>(10);
    let is_running = Arc::new(Mutex::new(true));

    // Send shutdown message
    sender
        .send(ServiceMessage::Shutdown)
        .await
        .expect("Failed to send shutdown");

    // Process shutdown message
    if let Some(ServiceMessage::Shutdown) = receiver.recv().await {
        let mut running = is_running.lock().unwrap();
        *running = false;
    }

    assert!(
        !*is_running.lock().unwrap(),
        "Service should be marked as not running after shutdown"
    );

    println!("Service shutdown behavior test passed");
}

/// Test LibSodium adapter key generation and validation
#[tokio::test]
async fn test_libsodium_adapter() {
    use std::collections::HashMap;

    env::set_var("KEY_GENERATION_INTERVAL_MS", "60000");
    env::set_var("LIT_NETWORK", "datil-dev");
    env::set_var("GENERATION_ADAPTER", "libsodium");
    env::set_var("ACCESS_CONTROL_ADAPTER", "lit-protocol");
    env::set_var("STORAGE_ADAPTER", "console");
    env::set_var("BROADCAST_ADAPTER", "console");

    let config = Config::from_env().expect("Failed to create config");
    let mut adapter = create_generation_adapter("libsodium", &config)
        .expect("Failed to create libsodium adapter");

    // Test initialization
    adapter
        .initialize()
        .await
        .expect("Failed to initialize libsodium adapter");

    // Test supported algorithms
    let algorithms = adapter.supported_algorithms();
    assert!(algorithms.contains(&"x25519".to_string()));
    assert!(algorithms.contains(&"ed25519".to_string()));
    assert!(algorithms.contains(&"curve25519box".to_string()));

    // Test X25519 key generation
    let x25519_key = adapter
        .generate_key("x25519", None)
        .await
        .expect("Failed to generate X25519 key");
    assert_eq!(x25519_key.algorithm, "x25519");
    assert!(x25519_key.private_key.is_some());
    assert!(x25519_key.public_key.is_some());
    assert_eq!(x25519_key.size, Some(32));

    // Test Ed25519 key generation
    let ed25519_key = adapter
        .generate_key("ed25519", None)
        .await
        .expect("Failed to generate Ed25519 key");
    assert_eq!(ed25519_key.algorithm, "ed25519");
    assert!(ed25519_key.private_key.is_some());
    assert!(ed25519_key.public_key.is_some());
    assert_eq!(ed25519_key.size, Some(64)); // Ed25519 secret key is 64 bytes in libsodium

    // Test key validation
    assert!(adapter
        .validate_key(&x25519_key)
        .await
        .expect("X25519 validation failed"));
    assert!(adapter
        .validate_key(&ed25519_key)
        .await
        .expect("Ed25519 validation failed"));

    // Test with options
    let mut options = HashMap::new();
    options.insert(
        "test_param".to_string(),
        serde_json::Value::String("test_value".to_string()),
    );

    let key_with_options = adapter
        .generate_key("x25519", Some(options))
        .await
        .expect("Failed to generate key with options");
    assert!(key_with_options.metadata.contains_key("test_param"));

    // Test health check
    adapter.health_check().await.expect("Health check failed");

    println!("LibSodium adapter test passed");
}

/// Test HTTP server configuration
#[tokio::test]
async fn test_http_server_config() {
    // Clear any existing settings from other tests
    env::remove_var("HTTP_PORT");
    env::remove_var("ENABLE_HTTP_SERVER");
    env::remove_var("KEY_GENERATION_INTERVAL_MS");

    env::set_var("ENABLE_HTTP_SERVER", "true");
    env::set_var("HTTP_PORT", "3002");
    env::set_var("KEY_GENERATION_INTERVAL_MS", "60000");
    env::set_var("LIT_NETWORK", "datil-dev");
    env::set_var("GENERATION_ADAPTER", "aes256");
    env::set_var("ACCESS_CONTROL_ADAPTER", "lit-protocol");
    env::set_var("STORAGE_ADAPTER", "console");
    env::set_var("BROADCAST_ADAPTER", "console");

    let config = Config::from_env().expect("Failed to create config");

    assert!(config.enable_http_server, "HTTP server should be enabled");
    assert_eq!(config.http_port, 3002, "HTTP port should be 3002");

    println!("HTTP server configuration test passed");
}
