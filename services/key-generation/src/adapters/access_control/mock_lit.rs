use super::super::{AccessControlAdapter, AdapterError, BaseAdapter, EncryptedKey, GeneratedKey};
use async_trait::async_trait;
use base64::{engine::general_purpose, Engine as _};
use chrono::Utc;
use lit_rust_sdk::types::UnifiedEvmContractConditionItem;
use lit_rust_sdk::{LitNetwork, ReturnValueTest, UnifiedAccessControlCondition};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

/// Mock Lit Protocol adapter for testing
///
/// This adapter simulates Lit Protocol encryption without making actual network calls.
/// It validates access control conditions format but returns fake encrypted data immediately.
/// Perfect for fast integration tests that don't need real encryption.
pub struct MockLitProtocolAdapter {
    name: String,
    lit_network: LitNetwork,
    default_conditions: Option<Vec<UnifiedAccessControlCondition>>,
    encryption_delay_ms: u64,
}

impl MockLitProtocolAdapter {
    pub fn new(config: &crate::config::Config) -> Result<Self, AdapterError> {
        // Parse Lit network
        let lit_network = match config.lit_network.to_lowercase().as_str() {
            "datil-dev" => LitNetwork::DatilDev,
            "datil-test" => LitNetwork::DatilTest,
            "datil" => LitNetwork::Datil,
            _ => {
                return Err(AdapterError::Configuration(format!(
                    "Unsupported Lit network: {}. Supported: datil-dev, datil-test, datil",
                    config.lit_network
                )))
            }
        };

        // Build default access control conditions if configured
        let default_conditions = Self::build_access_control_conditions(config)?;

        // Get optional encryption delay for more realistic simulation
        let encryption_delay_ms = config.mock_lit_encryption_delay_ms.unwrap_or(50);

        Ok(Self {
            name: "mock-lit-protocol".to_string(),
            lit_network,
            default_conditions,
            encryption_delay_ms,
        })
    }

    fn build_access_control_conditions(
        config: &crate::config::Config,
    ) -> Result<Option<Vec<UnifiedAccessControlCondition>>, AdapterError> {
        // If custom access control is provided, parse it
        if let Some(custom_json) = &config.custom_access_control {
            let conditions: Vec<UnifiedAccessControlCondition> = serde_json::from_str(custom_json)
                .map_err(|e| {
                    AdapterError::Configuration(format!(
                        "Invalid custom access control JSON: {}",
                        e
                    ))
                })?;
            return Ok(Some(conditions));
        }

        // Build standard EVM contract condition if configured
        if let (Some(contract_address), Some(chain)) = (
            &config.access_control_contract_address,
            &config
                .access_control_chain
                .as_ref()
                .or(config.lit_chain.as_ref()),
        ) {
            let function_name = config
                .access_control_function_name
                .as_deref()
                .unwrap_or("isUserWhitelisted");

            let expected_value = config
                .access_control_expected_value
                .as_deref()
                .unwrap_or("true");

            // Parse expected value as JSON (could be string, number, boolean)
            let expected_json_value = if expected_value == "true" {
                json!(true)
            } else if expected_value == "false" {
                json!(false)
            } else if let Ok(num) = expected_value.parse::<i64>() {
                json!(num)
            } else if let Ok(num) = expected_value.parse::<f64>() {
                json!(num)
            } else {
                json!(expected_value)
            };

            let evm_condition = UnifiedEvmContractConditionItem {
                condition_type: "evmContract".to_string(),
                contract_address: contract_address.clone(),
                function_name: function_name.to_string(),
                function_params: vec![":userAddress".to_string()],
                function_abi: json!({
                    "inputs": [{"name": "user", "type": "address"}],
                    "name": function_name,
                    "outputs": [{"name": "", "type": if expected_json_value.is_boolean() { "bool" } else { "uint256" }}],
                    "stateMutability": "view",
                    "type": "function"
                }),
                chain: chain.to_string(),
                return_value_test: ReturnValueTest {
                    comparator: "=".to_string(),
                    value: expected_json_value.to_string(),
                },
            };

            let unified_condition = UnifiedAccessControlCondition::EvmContract(evm_condition);

            return Ok(Some(vec![unified_condition]));
        }

        // No default conditions configured
        Ok(None)
    }
}

#[async_trait]
impl BaseAdapter for MockLitProtocolAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    async fn initialize(&mut self) -> Result<(), AdapterError> {
        tracing::info!(
            "Mock Lit Protocol adapter initialized (network: {:?}, delay: {}ms)",
            self.lit_network,
            self.encryption_delay_ms
        );
        Ok(())
    }

    async fn health_check(&self) -> Result<(), AdapterError> {
        // Mock health check always passes
        tracing::debug!("Mock Lit adapter health check passed (always succeeds in mock mode)");
        Ok(())
    }
}

#[async_trait]
impl AccessControlAdapter for MockLitProtocolAdapter {
    async fn encrypt_key(
        &self,
        key: &GeneratedKey,
        conditions: Option<Value>,
    ) -> Result<EncryptedKey, AdapterError> {
        // Determine access control conditions to use
        let access_conditions = if let Some(custom_conditions) = conditions {
            // Parse custom conditions - IMPORTANT: Validate format even in mock mode
            serde_json::from_value(custom_conditions).map_err(|e| {
                AdapterError::Encryption(format!("Invalid access control conditions: {}", e))
            })?
        } else if let Some(default_conditions) = &self.default_conditions {
            default_conditions.clone()
        } else {
            return Err(AdapterError::Encryption(
                "No access control conditions provided and no default conditions configured"
                    .to_string(),
            ));
        };

        // Simulate encryption delay if configured
        if self.encryption_delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(self.encryption_delay_ms)).await;
        }

        // Prepare data to "encrypt" - use the original key material
        let key_data = if key.algorithm.starts_with("rsa") {
            // For RSA keys, use the private key PEM
            key.private_key
                .as_ref()
                .unwrap_or(&key.key)
                .as_bytes()
                .to_vec()
        } else {
            // For symmetric keys, decrypt from base64 first
            general_purpose::STANDARD
                .decode(&key.key)
                .map_err(|e| AdapterError::Encryption(format!("Failed to decode key: {}", e)))?
        };

        // Create "encrypted" data - just base64 encode with a mock prefix
        let mock_encrypted_data = general_purpose::STANDARD.encode(format!(
            "MOCK_LIT_ENCRYPTED:{}:{}",
            key.id,
            general_purpose::STANDARD.encode(&key_data)
        ));

        // Create mock ciphertext (simulating Lit's response)
        let mock_ciphertext =
            general_purpose::STANDARD.encode(format!("mock_ciphertext_{}", key.id));

        // Create mock data hash (simulating Lit's hash)
        let mock_data_hash = general_purpose::STANDARD.encode(format!("mock_hash_{}", key.id));

        // Create metadata
        let mut metadata = key.metadata.clone();
        metadata.insert(
            "lit_network".to_string(),
            json!(format!("{:?}", self.lit_network)),
        );
        metadata.insert(
            "encryption_timestamp".to_string(),
            json!(Utc::now().to_rfc3339()),
        );
        metadata.insert("encryption_type".to_string(), json!("mock_lit_protocol"));

        // Get chain from access conditions or config
        let chain = match &access_conditions.first() {
            Some(UnifiedAccessControlCondition::EvmContract(cond)) => cond.chain.clone(),
            Some(UnifiedAccessControlCondition::SolRpc(cond)) => cond.chain.clone(),
            _ => "baseSepolia".to_string(), // Default fallback
        };

        // Create lit_format metadata (compatible with key-retrieval)
        let lit_format = json!({
            "ciphertext": mock_ciphertext,
            "dataToEncryptHash": mock_data_hash.clone(),
            "evmContractConditions": serde_json::to_value(&access_conditions)
                .unwrap_or_else(|_| json!([])),
            "chain": chain,
            "dataType": "bytes"
        });

        metadata.insert("lit_format".to_string(), lit_format);
        metadata.insert("data_to_encrypt_hash".to_string(), json!(mock_data_hash));

        tracing::debug!(
            "Mock encrypted key {} with {} access control conditions",
            key.id,
            access_conditions.len()
        );

        Ok(EncryptedKey {
            id: key.id,
            encrypted_data: mock_encrypted_data,
            algorithm: format!("{}-lit-mock", key.algorithm),
            access_control_conditions: serde_json::to_value(&access_conditions)
                .map_err(|e| AdapterError::Encryption(format!("Failed to serialize AC: {}", e)))?,
            lit_network: format!("{:?}", self.lit_network),
            metadata,
            created_at: Utc::now(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use std::collections::HashMap;
    use uuid::Uuid;

    fn create_test_config() -> crate::config::Config {
        crate::config::Config {
            key_generation_interval_ms: 30000,
            enable_http_server: false,
            http_port: 3000,
            lit_network: "datil-dev".to_string(),
            lit_chain: Some("baseSepolia".to_string()),
            generation_adapter: "aes256".to_string(),
            access_control_adapter: "mock-lit-protocol".to_string(),
            storage_adapter: "console".to_string(),
            broadcast_adapter: "console".to_string(),
            generation_keysize: Some(256),
            access_control_network: None,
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
            mock_lit_encryption_delay_ms: Some(10),
            enable_rollup_transactions: false,
            rollup_private_key: None,
            rollup_url: None,
        }
    }

    #[tokio::test]
    async fn test_mock_adapter_initialization() {
        let config = create_test_config();
        let mut adapter = MockLitProtocolAdapter::new(&config).unwrap();

        assert!(adapter.initialize().await.is_ok());
        assert_eq!(adapter.name(), "mock-lit-protocol");
    }

    #[tokio::test]
    async fn test_mock_adapter_health_check() {
        let config = create_test_config();
        let mut adapter = MockLitProtocolAdapter::new(&config).unwrap();
        adapter.initialize().await.unwrap();

        // Health check should always pass in mock mode
        assert!(adapter.health_check().await.is_ok());
    }

    #[tokio::test]
    async fn test_mock_encryption_with_default_conditions() {
        let config = create_test_config();
        let mut adapter = MockLitProtocolAdapter::new(&config).unwrap();
        adapter.initialize().await.unwrap();

        let key = GeneratedKey {
            id: Uuid::new_v4(),
            key: general_purpose::STANDARD.encode(b"test_key_data"),
            algorithm: "aes256".to_string(),
            size: Some(256),
            private_key: None,
            public_key: None,
            metadata: HashMap::new(),
            created_at: Utc::now(),
        };

        let encrypted = adapter.encrypt_key(&key, None).await.unwrap();

        assert_eq!(encrypted.id, key.id);

        // Decode base64 to check the mock format
        let decoded = general_purpose::STANDARD
            .decode(&encrypted.encrypted_data)
            .unwrap();
        let decoded_str = String::from_utf8(decoded).unwrap();
        assert!(decoded_str.contains("MOCK_LIT_ENCRYPTED"));

        assert!(!encrypted.access_control_conditions.is_null());
    }

    #[tokio::test]
    async fn test_mock_encryption_no_conditions_fails() {
        let mut config = create_test_config();
        config.access_control_contract_address = None; // Remove default conditions

        let mut adapter = MockLitProtocolAdapter::new(&config).unwrap();
        adapter.initialize().await.unwrap();

        let key = GeneratedKey {
            id: Uuid::new_v4(),
            key: general_purpose::STANDARD.encode(b"test_key_data"),
            algorithm: "aes256".to_string(),
            size: Some(256),
            private_key: None,
            public_key: None,
            metadata: HashMap::new(),
            created_at: Utc::now(),
        };

        // Should fail without AC conditions
        let result = adapter.encrypt_key(&key, None).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("No access control conditions"));
    }
}
