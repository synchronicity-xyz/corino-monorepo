//! Common utilities for integration tests

use std::env;
use std::time::Duration;
use tokio::time::timeout;
use tracing_subscriber;

/// Setup tracing for tests
pub fn setup_test_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter("debug")
        .with_test_writer()
        .try_init()
        .ok();
}

/// Setup test environment variables
pub fn setup_test_env() {
    // Key Generation Service
    env::set_var("KEY_GENERATION_INTERVAL_MS", "30000");
    env::set_var("ENABLE_HTTP_SERVER", "true");
    env::set_var("HTTP_PORT", "3000");
    env::set_var("LIT_NETWORK", "datil-dev");
    env::set_var("LIT_CHAIN", "baseSepolia");
    env::set_var("GENERATION_ADAPTER", "aes256");
    env::set_var("ACCESS_CONTROL_ADAPTER", "lit-protocol");
    env::set_var("STORAGE_ADAPTER", "lru-cache");
    env::set_var("BROADCAST_ADAPTER", "webhook");
    env::set_var("STORAGE_CAPACITY", "100");
    env::set_var("BROADCAST_WEBHOOK_URL", "http://localhost:3001/webhook");
    env::set_var("BROADCAST_API_KEY", "test-api-key");
    env::set_var("BROADCAST_INCLUDE_METADATA", "true");

    // Key Retrieval Service
    env::set_var("PORT", "3001");
    env::set_var("API_ENDPOINT", "http://localhost:3000");
    env::set_var("API_KEY", "test-api-key");
    env::set_var("CHAIN", "baseSepolia");
    env::set_var("DSTACK_KEY_ID", "eth-wallet");
    env::set_var("WEBHOOK_AUTH_KEY", "test-webhook-auth");

    // Logging
    env::set_var("RUST_LOG", "debug");
}

/// Setup test environment with Sepolia contract access control
pub fn setup_sepolia_test_env() {
    setup_test_env();

    // Configure real Sepolia contract for access control
    env::set_var(
        "ACCESS_CONTROL_CONTRACT_ADDRESS",
        "0x214fab4804719b40c04ebf70a43602a99b046bcd",
    );
    env::set_var("ACCESS_CONTROL_FUNCTION_NAME", "isUserWhitelisted");
    env::set_var("ACCESS_CONTROL_EXPECTED_VALUE", "true");
}

/// Wait for a service to be ready by checking health endpoint
pub async fn wait_for_service(
    url: &str,
    timeout_duration: Duration,
) -> Result<(), Box<dyn std::error::Error>> {
    let client = reqwest::Client::new();
    let health_url = format!("{}/health", url);

    timeout(timeout_duration, async {
        loop {
            match client.get(&health_url).send().await {
                Ok(response) if response.status().is_success() => {
                    tracing::info!("Service at {} is ready", url);
                    break;
                }
                Ok(_) => {
                    tracing::debug!("Service at {} not ready, retrying...", url);
                }
                Err(_) => {
                    tracing::debug!("Failed to connect to {}, retrying...", url);
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Ok(())
    })
    .await
    .map_err(|_| {
        Box::new(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "Service health check timed out",
        )) as Box<dyn std::error::Error>
    })?
}

/// Test HTTP client with authentication
pub fn create_test_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("Failed to create test HTTP client")
}

/// Helper to send authenticated request
pub async fn send_authenticated_request(
    client: &reqwest::Client,
    method: reqwest::Method,
    url: &str,
    api_key: Option<&str>,
    body: Option<serde_json::Value>,
) -> Result<reqwest::Response, reqwest::Error> {
    let mut request = client.request(method, url);

    if let Some(key) = api_key {
        request = request.header("Authorization", format!("Bearer {}", key));
    }

    if let Some(json_body) = body {
        request = request.json(&json_body);
    }

    request.send().await
}

/// Start a test key-generation service with dynamic port allocation
/// Returns (service, actual_port)
pub async fn start_test_key_generation_service(
    webhook_url: String,
) -> Result<(key_generation::service::KeyGenerationService, u16), anyhow::Error> {
    start_test_key_generation_service_with_capacity(webhook_url, 100).await
}

/// Start a test key-generation service with custom LRU cache capacity
pub async fn start_test_key_generation_service_with_capacity(
    webhook_url: String,
    cache_capacity: u32,
) -> Result<(key_generation::service::KeyGenerationService, u16), anyhow::Error> {
    use std::collections::HashMap;
    use tokio::net::TcpListener;

    // Bind to port 0 - OS assigns available port
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let actual_port = listener.local_addr()?.port();

    tracing::info!("Test service will use port {}", actual_port);

    // Create test config
    let config = key_generation::config::Config {
        key_generation_interval_ms: 30000,
        enable_http_server: true,
        http_port: actual_port,
        lit_network: "datil-dev".to_string(),
        lit_chain: Some("baseSepolia".to_string()),
        generation_adapter: "aes256".to_string(),
        access_control_adapter: "lit-protocol".to_string(),
        storage_adapter: "lru-cache".to_string(),
        broadcast_adapter: "webhook".to_string(),
        generation_keysize: Some(256),
        access_control_network: Some("datil-dev".to_string()),
        access_control_chain: Some("baseSepolia".to_string()),
        access_control_contract_address: Some(
            "0x214fab4804719b40c04ebf70a43602a99b046bcd".to_string(),
        ),
        access_control_function_name: Some("isUserWhitelisted".to_string()),
        access_control_expected_value: Some("true".to_string()),
        custom_access_control: None,
        storage_endpoint: None,
        storage_capacity: Some(cache_capacity),
        broadcast_webhook_url: Some(webhook_url),
        broadcast_api_key: None,
        broadcast_timeout: Some(5000),
        broadcast_use_colors: Some(false),
        broadcast_include_metadata: Some(true),
        notification_webhook: None,
        notification_api_key: None,
        extra_config: HashMap::new(),
        // Use mock adapter for fast tests
        use_mock_lit_protocol: true,
        mock_lit_encryption_delay_ms: Some(50),
        enable_rollup_transactions: false,
        rollup_private_key: None,
        rollup_url: None,
    };

    // Create service
    let mut service = key_generation::service::KeyGenerationService::new(config)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to create service: {}", e))?;

    // Start service in background task (message loop blocks forever)
    // We'll spawn it and wait for HTTP server to be ready
    tokio::spawn(async move {
        match service.start_with_listener(listener).await {
            Ok(_) => tracing::info!("Service task completed"),
            Err(e) => tracing::error!("Service task failed: {}", e),
        }
    });

    // Wait for HTTP server to become ready
    let client = reqwest::Client::new();
    let health_url = format!("http://127.0.0.1:{}/health", actual_port);

    for attempt in 1..=30 {
        match client.get(&health_url).send().await {
            Ok(resp) if resp.status().is_success() => {
                tracing::info!("HTTP server ready after {} attempts", attempt);
                break;
            }
            _ => {
                if attempt == 30 {
                    return Err(anyhow::anyhow!("Service failed to start within 3 seconds"));
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }

    tracing::info!("Test service started successfully on port {}", actual_port);

    // Create a dummy service handle for API compatibility
    // (the real service is running in the background task)
    let dummy_config = key_generation::config::Config {
        key_generation_interval_ms: 30000,
        enable_http_server: false,
        http_port: actual_port,
        lit_network: "datil-dev".to_string(),
        lit_chain: Some("baseSepolia".to_string()),
        generation_adapter: "aes256".to_string(),
        access_control_adapter: "lit-protocol".to_string(),
        storage_adapter: "console".to_string(),
        broadcast_adapter: "console".to_string(),
        generation_keysize: Some(256),
        access_control_network: Some("datil-dev".to_string()),
        access_control_chain: Some("baseSepolia".to_string()),
        access_control_contract_address: Some(
            "0x214fab4804719b40c04ebf70a43602a99b046bcd".to_string(),
        ),
        access_control_function_name: Some("isUserWhitelisted".to_string()),
        access_control_expected_value: Some("true".to_string()),
        custom_access_control: None,
        storage_endpoint: None,
        storage_capacity: Some(100),
        broadcast_webhook_url: None,
        broadcast_api_key: None,
        broadcast_timeout: Some(5000),
        broadcast_use_colors: Some(false),
        broadcast_include_metadata: Some(true),
        notification_webhook: None,
        notification_api_key: None,
        extra_config: HashMap::new(),
        use_mock_lit_protocol: true,
        mock_lit_encryption_delay_ms: Some(50),
        enable_rollup_transactions: false,
        rollup_private_key: None,
        rollup_url: None,
    };

    let dummy_service = key_generation::service::KeyGenerationService::new(dummy_config)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to create dummy service: {}", e))?;

    Ok((dummy_service, actual_port))
}

/// Create a test key-retrieval service configured to talk to a local key-generation service
pub fn create_test_retrieval_service(gen_port: u16) -> key_retrieval::service::KeyRetrievalService {
    use key_retrieval::config::{DstackConfig, KeyRetrievalConfig};

    let config = KeyRetrievalConfig {
        api_endpoint: format!("http://127.0.0.1:{}", gen_port),
        api_key: None,
        lit_network: "datil-dev".to_string(),
        chain: "baseSepolia".to_string(),
        dstack_config: DstackConfig {
            key_id: "test-key".to_string(),
            chain: "baseSepolia".to_string(),
            dstack_url: None,
            key_path: None,
            simulator_mode: false,
        },
        slot_delay: 1,
        websocket_url: None,
    };
    key_retrieval::service::KeyRetrievalService::new(config)
}
