use super::super::{AccessControlAdapter, AdapterError, BaseAdapter, EncryptedKey, GeneratedKey};
use async_trait::async_trait;
use base64::{engine::general_purpose, Engine as _};
use chrono::Utc;
use ethabi::{Function, Param, ParamType, StateMutability};
use lit_rust_sdk::types::{
    AccessControlCondition, EvmContractCondition, ReturnValueTest, ReturnValueTestV2,
};
use lit_rust_sdk::{EncryptRequest, LitNetwork, LitNodeClient, LitNodeClientConfig};
use serde_json::{json, Value};

pub struct LitProtocolAdapter {
    name: String,
    client: Option<LitNodeClient>,
    lit_network: LitNetwork,
    default_conditions: Option<serde_json::Value>,
}

impl LitProtocolAdapter {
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

        let default_conditions = Self::build_access_control_conditions(config)?;

        Ok(Self {
            name: "lit-protocol".to_string(),
            client: None,
            lit_network,
            default_conditions,
        })
    }

    fn build_access_control_conditions(
        config: &crate::config::Config,
    ) -> Result<Option<serde_json::Value>, AdapterError> {
        if let Some(custom_json) = &config.custom_access_control {
            let conditions: serde_json::Value = serde_json::from_str(custom_json).map_err(|e| {
                AdapterError::Configuration(format!("Invalid custom access control JSON: {}", e))
            })?;
            return Ok(Some(conditions));
        }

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

            let evm_condition = EvmContractCondition {
                contract_address: contract_address.clone(),
                function_name: function_name.to_string(),
                function_params: vec![":userAddress".to_string()],
                function_abi: Function {
                    inputs: vec![Param {
                        internal_type: None,
                        name: "user".to_string(),
                        kind: ParamType::Address,
                    }],
                    name: function_name.to_string(),
                    outputs: vec![Param {
                        internal_type: None,
                        name: "".to_string(),
                        kind: ParamType::Bool,
                    }],
                    state_mutability: StateMutability::View,
                    #[allow(deprecated)]
                    constant: Some(false), // Required for Lit Protocol compatibility
                },
                chain: chain.to_string(),
                return_value_test: ReturnValueTestV2 {
                    key: "".to_string(),
                    comparator: "=".to_string(),
                    value: expected_value.to_string(),
                },
            };

            let serialized = serde_json::to_value(vec![evm_condition]).map_err(|e| {
                AdapterError::Configuration(format!("Failed to serialize EVM condition: {}", e))
            })?;
            return Ok(Some(serialized));
        }

        // No default conditions configured - fail fast for security
        Ok(None)
    }
}

#[async_trait]
impl BaseAdapter for LitProtocolAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    async fn initialize(&mut self) -> Result<(), AdapterError> {
        let config = LitNodeClientConfig {
            lit_network: self.lit_network,
            alert_when_unauthorized: false,
            debug: false,
            connect_timeout: std::time::Duration::from_secs(30),
            check_node_attestation: false,
        };

        let mut client = LitNodeClient::new(config).await.map_err(|e| {
            AdapterError::Configuration(format!("Failed to create Lit client: {:?}", e))
        })?;

        // Connect to the Lit network
        client.connect().await.map_err(|e| {
            AdapterError::Configuration(format!("Failed to connect to Lit network: {:?}", e))
        })?;

        tracing::info!(
            "Lit Protocol adapter connected to {} nodes on network {:?}",
            client.connected_nodes().len(),
            self.lit_network
        );

        self.client = Some(client);
        Ok(())
    }

    async fn health_check(&self) -> Result<(), AdapterError> {
        if let Some(client) = &self.client {
            if client.connected_nodes().is_empty() {
                return Err(AdapterError::HealthCheck(
                    "No connected Lit nodes".to_string(),
                ));
            }
            Ok(())
        } else {
            Err(AdapterError::HealthCheck(
                "Lit client not initialized".to_string(),
            ))
        }
    }
}

#[async_trait]
impl AccessControlAdapter for LitProtocolAdapter {
    async fn encrypt_key(
        &self,
        key: &GeneratedKey,
        conditions: Option<Value>,
    ) -> Result<EncryptedKey, AdapterError> {
        let client = self
            .client
            .as_ref()
            .ok_or_else(|| AdapterError::Encryption("Lit client not initialized".to_string()))?;

        let access_conditions = if let Some(custom_conditions) = conditions {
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

        let key_data = if key.algorithm.starts_with("rsa") {
            key.private_key
                .as_ref()
                .unwrap_or(&key.key)
                .as_bytes()
                .to_vec()
        } else {
            general_purpose::STANDARD
                .decode(&key.key)
                .map_err(|e| AdapterError::Encryption(format!("Failed to decode key: {}", e)))?
        };

        let encrypt_request = if let Ok(evm_conditions) =
            serde_json::from_value::<Vec<EvmContractCondition>>(access_conditions.clone())
        {
            EncryptRequest {
                data_to_encrypt: key_data,
                access_control_conditions: None,
                evm_contract_conditions: Some(evm_conditions),
                sol_rpc_conditions: None,
                unified_access_control_conditions: None,
            }
        } else if let Ok(simple_conditions) =
            serde_json::from_value::<Vec<AccessControlCondition>>(access_conditions.clone())
        {
            EncryptRequest {
                data_to_encrypt: key_data,
                access_control_conditions: Some(simple_conditions),
                evm_contract_conditions: None,
                sol_rpc_conditions: None,
                unified_access_control_conditions: None,
            }
        } else {
            return Err(AdapterError::Encryption(
                "Invalid access control conditions format".to_string(),
            ));
        };

        let encrypted_result = client
            .encrypt(encrypt_request)
            .await
            .map_err(|e| AdapterError::Encryption(format!("Lit encryption failed: {:?}", e)))?;
        let mut metadata = key.metadata.clone();
        metadata.insert(
            "lit_network".to_string(),
            json!(format!("{:?}", self.lit_network)),
        );
        metadata.insert(
            "encryption_timestamp".to_string(),
            json!(Utc::now().to_rfc3339()),
        );
        metadata.insert(
            "data_to_encrypt_hash".to_string(),
            json!(encrypted_result.data_to_encrypt_hash),
        );

        let encrypted_key = EncryptedKey {
            id: key.id,
            encrypted_data: encrypted_result.ciphertext,
            // Store original unified format for backward compatibility
            access_control_conditions: json!(access_conditions),
            lit_network: format!("{:?}", self.lit_network),
            algorithm: key.algorithm.clone(),
            metadata,
            created_at: key.created_at,
        };

        Ok(encrypted_key)
    }
}
