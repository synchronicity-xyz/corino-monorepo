use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BroadcastEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(rename = "keyId")]
    pub key_id: String,
    pub timestamp: DateTime<Utc>,
    #[serde(rename = "slotNumber")]
    pub slot_number: Option<u64>,
    pub metadata: Option<HashMap<String, serde_json::Value>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LitFormatData {
    pub ciphertext: String,
    #[serde(rename = "dataToEncryptHash")]
    pub data_to_encrypt_hash: String,
    #[serde(rename = "evmContractConditions")]
    pub evm_contract_conditions: Vec<serde_json::Value>,
    pub chain: String,
    #[serde(rename = "dataType")]
    pub data_type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncryptedKeyMetadata {
    pub id: String,
    pub timestamp: String,
    #[serde(rename = "dataToEncryptHash")]
    pub data_to_encrypt_hash: String,
    pub chain: String,
    #[serde(rename = "litFormat")]
    pub lit_format: LitFormatData,
    #[serde(rename = "conditionsUsed")]
    pub conditions_used: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncryptedKeyData {
    #[serde(rename = "encryptedData")]
    pub encrypted_data: String,
    #[serde(rename = "accessControlConditions")]
    pub access_control_conditions: Vec<serde_json::Value>,
    pub algorithm: String,
    pub metadata: EncryptedKeyMetadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyGenerationPayload {
    #[serde(rename = "keyId")]
    pub key_id: String,
    #[serde(rename = "encryptedKey")]
    pub encrypted_key: EncryptedKeyData,
    #[serde(rename = "retrievedAt")]
    pub retrieved_at: String,
    #[serde(rename = "slotNumber")]
    pub slot_number: Option<u64>,
}

// New types for rollup events
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollupModuleRef {
    #[serde(rename = "type")]
    pub module_type: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyGeneratedEvent {
    pub key_type: String,
    pub key_hash: String,
    pub ciphertext: Vec<u8>,
    pub access_control_conditions: Vec<u8>,
    pub slot_number: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollupEventValue {
    pub key_generated: KeyGeneratedEvent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollupEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub number: u64,
    pub key: String,
    pub value: RollupEventValue,
    pub module: RollupModuleRef,
    pub tx_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum WebhookPayload {
    Broadcast(BroadcastEvent),
    KeyGeneration(Box<KeyGenerationPayload>),
    RollupEvent(Box<RollupEvent>),
}

impl WebhookPayload {
    pub fn is_broadcast_event(&self) -> bool {
        matches!(self, WebhookPayload::Broadcast(_))
    }

    pub fn is_key_generation_payload(&self) -> bool {
        matches!(self, WebhookPayload::KeyGeneration(_))
    }

    pub fn is_key_generated_rollup_event(&self) -> bool {
        match self {
            WebhookPayload::RollupEvent(event) => {
                event.event_type == "event"
                    && event.key == "KeyManagement/KeyGenerated"
                    && event.module.name == "NebulaKeyManagement"
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyRetrievalResult {
    #[serde(rename = "keyId")]
    pub key_id: String,
    #[serde(rename = "decryptedData")]
    pub decrypted_data: String, // base64 encoded
    pub metadata: KeyRetrievalMetadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyRetrievalMetadata {
    pub timestamp: Option<i64>,
    pub chain: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyListResponse {
    pub keys: Vec<KeyInfo>,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyInfo {
    pub id: String,
    pub timestamp: Option<i64>,
    pub chain: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusResponse {
    pub connected: bool,
    #[serde(rename = "hasSessionSigs")]
    pub has_session_sigs: bool,
    pub config: ServiceConfig,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServiceConfig {
    #[serde(rename = "apiEndpoint")]
    pub api_endpoint: String,
    #[serde(rename = "litNetwork")]
    pub lit_network: String,
    pub chain: String,
    #[serde(rename = "keyId")]
    pub key_id: String,
    #[serde(rename = "slotDelay")]
    pub slot_delay: u64,
    #[serde(rename = "simulatorMode")]
    pub simulator_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: String,
    #[serde(rename = "errorCode", skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuccessResponse {
    pub success: bool,
    pub message: Option<String>,
    pub timestamp: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json;

    fn assert_json_round_trip<T>(original: &T)
    where
        T: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug,
    {
        let json_str = serde_json::to_string(original).expect("Failed to serialize");
        let deserialized: T = serde_json::from_str(&json_str).expect("Failed to deserialize");
        assert_eq!(*original, deserialized, "Round trip failed");
    }

    #[test]
    fn test_broadcast_event_serialization() {
        let event = BroadcastEvent {
            event_type: "key_available".to_string(),
            key_id: "test-key-123".to_string(),
            timestamp: Utc::now(),
            metadata: Some(HashMap::from([
                ("source".to_string(), serde_json::json!("key-generation")),
                ("version".to_string(), serde_json::json!("1.0")),
            ])),
            slot_number: Some(1),
        };

        assert_json_round_trip(&event);

        // Test JSON structure
        let json_str = serde_json::to_string(&event).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["type"], "key_available");
        assert_eq!(parsed["keyId"], "test-key-123");
    }

    #[test]
    fn test_lit_format_data_serialization() {
        let lit_data = LitFormatData {
            ciphertext: "encrypted_data_here".to_string(),
            data_to_encrypt_hash: "hash123".to_string(),
            evm_contract_conditions: vec![serde_json::json!({"test": true})],
            chain: "baseSepolia".to_string(),
            data_type: "base64".to_string(),
        };

        assert_json_round_trip(&lit_data);

        let json_str = serde_json::to_string(&lit_data).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["dataToEncryptHash"], "hash123");
        assert_eq!(parsed["evmContractConditions"][0]["test"], true);
    }

    #[test]
    fn test_encrypted_key_data_complete_structure() {
        let encrypted_key = EncryptedKeyData {
            encrypted_data: "base64_encrypted_key".to_string(),
            access_control_conditions: vec![serde_json::json!({"contractAddress": "0x123"})],
            algorithm: "aes256".to_string(),
            metadata: EncryptedKeyMetadata {
                id: "key-id-456".to_string(),
                timestamp: "2025-01-13T12:00:00Z".to_string(),
                data_to_encrypt_hash: "hash456".to_string(),
                chain: "baseSepolia".to_string(),
                lit_format: LitFormatData {
                    ciphertext: "ciphertext123".to_string(),
                    data_to_encrypt_hash: "hash456".to_string(),
                    evm_contract_conditions: vec![],
                    chain: "baseSepolia".to_string(),
                    data_type: "base64".to_string(),
                },
                conditions_used: "evmContractConditions".to_string(),
            },
        };

        assert_json_round_trip(&encrypted_key);
        assert_eq!(encrypted_key.algorithm, "aes256");
        assert_eq!(encrypted_key.metadata.id, "key-id-456");
    }

    #[test]
    fn test_key_generation_payload_serialization() {
        let payload = KeyGenerationPayload {
            key_id: "generated-key-789".to_string(),
            encrypted_key: EncryptedKeyData {
                encrypted_data: "encrypted".to_string(),
                access_control_conditions: vec![],
                algorithm: "rsa2048".to_string(),
                metadata: EncryptedKeyMetadata {
                    id: "key-789".to_string(),
                    timestamp: "2025-01-13T12:00:00Z".to_string(),
                    data_to_encrypt_hash: "hash789".to_string(),
                    chain: "ethereum".to_string(),
                    lit_format: LitFormatData {
                        ciphertext: "cipher789".to_string(),
                        data_to_encrypt_hash: "hash789".to_string(),
                        evm_contract_conditions: vec![],
                        chain: "ethereum".to_string(),
                        data_type: "base64".to_string(),
                    },
                    conditions_used: "accessControlConditions".to_string(),
                },
            },
            retrieved_at: "2025-01-13T12:05:00Z".to_string(),
            slot_number: Some(1),
        };

        assert_json_round_trip(&payload);

        let json_str = serde_json::to_string(&payload).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["keyId"], "generated-key-789");
        assert_eq!(parsed["retrievedAt"], "2025-01-13T12:05:00Z");
    }

    #[test]
    fn test_key_retrieval_result_structure() {
        let result = KeyRetrievalResult {
            key_id: "retrieved-key-123".to_string(),
            decrypted_data: "base64_decoded_key_data".to_string(),
            metadata: KeyRetrievalMetadata {
                timestamp: Some(1704000000000),
                chain: "polygon".to_string(),
            },
        };

        assert_json_round_trip(&result);

        let json_str = serde_json::to_string(&result).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["keyId"], "retrieved-key-123");
        assert_eq!(parsed["decryptedData"], "base64_decoded_key_data");
        assert_eq!(parsed["metadata"]["chain"], "polygon");
    }

    #[test]
    fn test_key_list_response() {
        let response = KeyListResponse {
            keys: vec![
                KeyInfo {
                    id: "key-1".to_string(),
                    timestamp: Some(1704000000000),
                    chain: "ethereum".to_string(),
                },
                KeyInfo {
                    id: "key-2".to_string(),
                    timestamp: None,
                    chain: "baseSepolia".to_string(),
                },
            ],
            total: 2,
        };

        assert_json_round_trip(&response);
        assert_eq!(response.keys.len(), 2);
        assert_eq!(response.total, 2);
        assert_eq!(response.keys[0].id, "key-1");
        assert_eq!(response.keys[1].timestamp, None);
    }

    #[test]
    fn test_status_response() {
        let status = StatusResponse {
            connected: true,
            has_session_sigs: true,
            config: ServiceConfig {
                api_endpoint: "http://localhost:3000".to_string(),
                lit_network: "datil-dev".to_string(),
                chain: "baseSepolia".to_string(),
                key_id: "eth-wallet".to_string(),
                slot_delay: 1,
                simulator_mode: false,
            },
            timestamp: Utc::now(),
        };

        assert_json_round_trip(&status);

        let json_str = serde_json::to_string(&status).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["connected"], true);
        assert_eq!(parsed["hasSessionSigs"], true);
        assert_eq!(parsed["config"]["litNetwork"], "datil-dev");
    }

    #[test]
    fn test_health_response() {
        let healthy = HealthResponse {
            status: "healthy".to_string(),
            timestamp: Utc::now(),
        };

        assert_json_round_trip(&healthy);
        assert_eq!(healthy.status, "healthy");

        let unhealthy = HealthResponse {
            status: "unhealthy".to_string(),
            timestamp: Utc::now(),
        };

        assert_json_round_trip(&unhealthy);
        assert_eq!(unhealthy.status, "unhealthy");
    }

    #[test]
    fn test_error_response() {
        let error_with_code = ErrorResponse {
            error: "Decryption failed".to_string(),
            error_code: Some("DECRYPTION_ERROR".to_string()),
        };

        assert_json_round_trip(&error_with_code);

        let error_without_code = ErrorResponse {
            error: "Unknown error".to_string(),
            error_code: None,
        };

        assert_json_round_trip(&error_without_code);

        // Test skip_serializing_if for None error_code
        let json_str = serde_json::to_string(&error_without_code).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert!(parsed.get("errorCode").is_none());
    }

    #[test]
    fn test_success_response() {
        let success_with_message = SuccessResponse {
            success: true,
            message: Some("Operation completed successfully".to_string()),
            timestamp: Utc::now(),
        };

        assert_json_round_trip(&success_with_message);

        let success_without_message = SuccessResponse {
            success: true,
            message: None,
            timestamp: Utc::now(),
        };

        assert_json_round_trip(&success_without_message);
    }

    #[test]
    fn test_key_metadata_optional_timestamp() {
        let with_timestamp = KeyRetrievalMetadata {
            timestamp: Some(1704000000000),
            chain: "arbitrum".to_string(),
        };

        assert_json_round_trip(&with_timestamp);

        let without_timestamp = KeyRetrievalMetadata {
            timestamp: None,
            chain: "optimism".to_string(),
        };

        assert_json_round_trip(&without_timestamp);
    }
}
