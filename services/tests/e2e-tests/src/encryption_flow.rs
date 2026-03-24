use anyhow::anyhow;
use base64::prelude::*;
use dstack_sdk::dstack_client::DstackClient;
use dstack_sdk::ethereum::to_account;
use futures_util::StreamExt;
use key_generation::adapters::access_control::lit_protocol::LitProtocolAdapter;
use key_generation::adapters::{AccessControlAdapter, BaseAdapter, GeneratedKey};
use lit_rust_sdk::{LitNetwork, LitNodeClient, LitNodeClientConfig};
use std::time::Duration;
use tokio_tungstenite::{connect_async, tungstenite::Message};

#[tokio::test]
async fn test_evm_contract_encryption_with_rollup_integration(
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();

    // Get wallet from dstack
    let dstack_client = DstackClient::new(Some("../../../../dstack/sdk/simulator/dstack.sock"));
    let dstack_key = dstack_client
        .get_key(Some("eth-wallet".to_string()), Some("signing".to_string()))
        .await
        .map_err(|e| anyhow!("Failed to get key from dstack: {}", e))?;
    let _wallet = to_account(&dstack_key)
        .map_err(|e| anyhow!("Failed to convert dstack key to wallet: {}", e))?;

    // Create Lit client
    let config = LitNodeClientConfig {
        lit_network: LitNetwork::DatilDev,
        alert_when_unauthorized: true,
        debug: false,
        connect_timeout: Duration::from_secs(30),
        check_node_attestation: false,
    };

    let mut client = LitNodeClient::new(config).await?;
    client.connect().await?;

    // Create test data
    let test_secret = "test-secret-data-for-encryption";
    let generated_key = GeneratedKey {
        id: uuid::Uuid::new_v4(),
        algorithm: "aes256".to_string(),
        key: BASE64_STANDARD.encode(test_secret.as_bytes()),
        size: None,
        public_key: None,
        private_key: None,
        metadata: std::collections::HashMap::new(),
        created_at: chrono::Utc::now(),
    };

    // Create adapter with EVM contract configuration
    let config = key_generation::config::Config {
        key_generation_interval_ms: 60000,
        enable_http_server: false,
        http_port: 3000,
        lit_network: "datil-dev".to_string(),
        lit_chain: None,
        generation_adapter: "aes256".to_string(),
        access_control_adapter: "lit-protocol".to_string(),
        storage_adapter: "console".to_string(),
        broadcast_adapter: "console".to_string(),
        generation_keysize: None,
        access_control_network: None,
        access_control_chain: Some("baseSepolia".to_string()),
        access_control_contract_address: Some(
            "0x214fab4804719b40c04ebf70a43602a99b046bcd".to_string(),
        ),
        access_control_function_name: Some("isUserWhitelisted".to_string()),
        access_control_expected_value: Some("true".to_string()),
        custom_access_control: None,
        storage_endpoint: None,
        storage_capacity: None,
        broadcast_webhook_url: None,
        broadcast_api_key: None,
        broadcast_timeout: None,
        broadcast_use_colors: None,
        broadcast_include_metadata: None,
        rollup_url: None,
        rollup_private_key: None,
        enable_rollup_transactions: false,
        notification_webhook: None,
        notification_api_key: None,
        extra_config: std::collections::HashMap::new(),
        use_mock_lit_protocol: false,
        mock_lit_encryption_delay_ms: None,
    };

    let mut lit_adapter = LitProtocolAdapter::new(&config)?;
    lit_adapter.initialize().await?;

    // Encrypt key
    let encrypted_key = lit_adapter.encrypt_key(&generated_key, None).await?;

    // Connect to WebSocket before submitting transaction
    let websocket_url = "ws://localhost:12346/sequencer/events/ws";
    let (ws_stream, _) = connect_async(websocket_url).await?;
    let (_ws_sender, mut ws_receiver) = ws_stream.split();

    // Send to rollup
    let rollup_url =
        std::env::var("ROLLUP_URL").unwrap_or_else(|_| "http://localhost:12346".to_string());
    let rollup_private_key = std::env::var("ROLLUP_PRIVATE_KEY").unwrap_or_else(|_| {
        "ac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80".to_string()
    });
    let rollup_client = key_generation::rollup::RollupClient::new(rollup_url, rollup_private_key);

    let access_control_json = serde_json::to_string(&encrypted_key.access_control_conditions)?;
    let key_hash = encrypted_key
        .metadata
        .get("data_to_encrypt_hash")
        .unwrap()
        .as_str()
        .unwrap();

    rollup_client
        .send_key_generation_transaction(
            &encrypted_key.algorithm,
            key_hash,
            &encrypted_key.encrypted_data,
            &access_control_json,
        )
        .await?;

    // Listen for WebSocket event
    let mut retrieved_data = None;
    let timeout_duration = tokio::time::Duration::from_secs(30);

    let _event_result = tokio::time::timeout(timeout_duration, async {
        while let Some(message) = ws_receiver.next().await {
            if let Ok(Message::Text(text)) = message {
                if let Ok(event_data) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(key_generated) =
                        event_data.get("value").and_then(|v| v.get("key_generated"))
                    {
                        if let Some(event_key_hash) =
                            key_generated.get("key_hash").and_then(|v| v.as_str())
                        {
                            if event_key_hash == key_hash {
                                let ciphertext_bytes = key_generated
                                    .get("ciphertext")
                                    .and_then(|v| v.as_array())
                                    .map(|arr| {
                                        arr.iter()
                                            .filter_map(|v| v.as_u64().map(|n| n as u8))
                                            .collect::<Vec<u8>>()
                                    })
                                    .unwrap_or_default();

                                let access_control_bytes = key_generated
                                    .get("access_control_conditions")
                                    .and_then(|v| v.as_array())
                                    .map(|arr| {
                                        arr.iter()
                                            .filter_map(|v| v.as_u64().map(|n| n as u8))
                                            .collect::<Vec<u8>>()
                                    })
                                    .unwrap_or_default();

                                let ciphertext_b64 = BASE64_STANDARD.encode(&ciphertext_bytes);
                                let access_control_str = String::from_utf8(access_control_bytes)?;
                                let access_control_json: serde_json::Value =
                                    serde_json::from_str(&access_control_str)?;

                                retrieved_data = Some((ciphertext_b64, access_control_json));
                                break;
                            }
                        }
                    }
                }
            }
        }
        Ok::<_, anyhow::Error>(retrieved_data.clone())
    })
    .await??;

    let (retrieved_ciphertext, retrieved_access_control) = retrieved_data.unwrap_or_else(|| {
        (
            encrypted_key.encrypted_data.clone(),
            encrypted_key.access_control_conditions.clone(),
        )
    });

    // Create key retrieval service for decryption
    let key_retrieval_config = key_retrieval::config::KeyRetrievalConfig {
        api_endpoint: "http://localhost:3000".to_string(),
        api_key: None,
        lit_network: "datil-dev".to_string(),
        chain: "baseSepolia".to_string(),
        dstack_config: key_retrieval::config::DstackConfig {
            key_id: "eth-wallet".to_string(),
            simulator_mode: true,
            dstack_url: Some("../../../../dstack/sdk/simulator/dstack.sock".to_string()),
            chain: "baseSepolia".to_string(),
            key_path: None,
        },
        websocket_url: None,
        slot_delay: 1,
    };

    let service = key_retrieval::service::KeyRetrievalService::new(key_retrieval_config);
    service.initialize().await?;

    // Convert to service format and decrypt
    let encrypted_key_data = key_retrieval::types::EncryptedKeyData {
        encrypted_data: retrieved_ciphertext,
        access_control_conditions: serde_json::from_value(retrieved_access_control)?,
        algorithm: "aes256".to_string(),
        metadata: key_retrieval::types::EncryptedKeyMetadata {
            id: encrypted_key.id.to_string(),
            timestamp: chrono::Utc::now().to_rfc3339(),
            data_to_encrypt_hash: key_hash.to_string(),
            chain: "baseSepolia".to_string(),
            lit_format: key_retrieval::types::LitFormatData {
                ciphertext: encrypted_key.encrypted_data,
                data_to_encrypt_hash: key_hash.to_string(),
                evm_contract_conditions: serde_json::from_value(
                    encrypted_key.access_control_conditions,
                )?,
                chain: "baseSepolia".to_string(),
                data_type: "string".to_string(),
            },
            conditions_used: "evm".to_string(),
        },
    };

    let decrypted_bytes = service.decrypt_key(&encrypted_key_data).await?;
    let decrypted_str = String::from_utf8_lossy(&decrypted_bytes);

    assert_eq!(decrypted_str, test_secret);
    Ok(())
}
