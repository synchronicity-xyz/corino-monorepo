//! Common types used across Nebula KMS services

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Health status information for a service component
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthStatus {
    pub adapter_name: String,
    pub adapter_type: String,
    pub status: String,
    pub last_check: DateTime<Utc>,
    pub error: Option<String>,
}

/// Service status response
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub service_name: String,
    pub version: String,
    pub status: String,
    pub uptime: u64,
    pub components: Vec<HealthStatus>,
    pub timestamp: DateTime<Utc>,
}

/// Common key metadata
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyMetadata {
    pub id: Uuid,
    pub algorithm: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub tags: std::collections::HashMap<String, String>,
}

/// Key generation event for webhooks
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyGeneratedEvent {
    pub event_type: String,
    pub key_id: Uuid,
    pub algorithm: String,
    pub timestamp: DateTime<Utc>,
    pub metadata: Option<serde_json::Value>,
}

/// Webhook payload that can contain different event types
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum WebhookPayload {
    KeyGenerated(KeyGeneratedEvent),
    BroadcastEvent(BroadcastEvent),
    Custom(serde_json::Value),
}

impl WebhookPayload {
    pub fn is_key_generation_payload(&self) -> bool {
        matches!(self, WebhookPayload::KeyGenerated(_))
    }

    pub fn is_broadcast_event(&self) -> bool {
        matches!(self, WebhookPayload::BroadcastEvent(_))
    }
}

/// Broadcast event structure (from key-generation service)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BroadcastEvent {
    pub event_type: String,
    pub key_id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub metadata: Option<BroadcastMetadata>,
}

/// Metadata for broadcast events
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BroadcastMetadata {
    pub algorithm: String,
    pub storage_location: Option<String>,
    pub http_endpoint: Option<String>,
    pub adapters: AdapterInfo,
}

/// Information about adapters used in key generation
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdapterInfo {
    pub generation: String,
    pub access_control: String,
    pub storage: String,
    pub broadcast: String,
}

/// Generated key structure containing raw key material
///
/// This represents the output from key generation before any encryption
/// or access control is applied.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedKey {
    pub id: Uuid,
    pub algorithm: String,
    pub key: String, // Base64 encoded key material
    pub size: Option<u32>,
    pub public_key: Option<String>,  // For asymmetric keys
    pub private_key: Option<String>, // For asymmetric keys
    pub metadata: std::collections::HashMap<String, serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

/// Encrypted key structure with Lit Protocol access control
///
/// This represents a key that has been encrypted using Lit Protocol's
/// distributed encryption and has associated access control conditions.
/// Field names use camelCase for JSON serialization to match the wire format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncryptedKey {
    #[serde(rename = "keyId")]
    pub id: Uuid,
    #[serde(rename = "encryptedData")]
    pub encrypted_data: String, // Base64 encoded encrypted data
    #[serde(rename = "accessControlConditions")]
    pub access_control_conditions: serde_json::Value,
    #[serde(rename = "litNetwork")]
    pub lit_network: String,
    pub algorithm: String,
    pub metadata: std::collections::HashMap<String, serde_json::Value>,
    #[serde(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
}

/// Pagination parameters for list endpoints
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaginationParams {
    pub offset: Option<usize>,
    pub limit: Option<usize>,
}

impl Default for PaginationParams {
    fn default() -> Self {
        Self {
            offset: Some(0),
            limit: Some(10),
        }
    }
}

/// List response with pagination
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListResponse<T> {
    pub items: Vec<T>,
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub has_more: bool,
}

impl<T> ListResponse<T> {
    pub fn new(items: Vec<T>, total: usize, offset: usize, limit: usize) -> Self {
        let has_more = offset + items.len() < total;
        Self {
            items,
            total,
            offset,
            limit,
            has_more,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestAssertions, TestDataGenerator};
    use serde_json;
    use std::collections::HashMap;

    #[test]
    fn test_health_status_serialization() {
        let health = TestDataGenerator::health_status("test-adapter", "generation", true);
        TestAssertions::assert_json_round_trip(&health);

        // Test unhealthy status
        let unhealthy = TestDataGenerator::health_status("test-adapter", "generation", false);
        assert!(unhealthy.error.is_some());
        TestAssertions::assert_json_round_trip(&unhealthy);
    }

    #[test]
    fn test_service_status_construction() {
        let service = TestDataGenerator::service_status("key-generation", "1.0.0");

        assert_eq!(service.service_name, "key-generation");
        assert_eq!(service.version, "1.0.0");
        assert_eq!(service.status, "running");
        assert_eq!(service.uptime, 3600);
        assert_eq!(service.components.len(), 2);
        TestAssertions::assert_recent_timestamp(&service.timestamp);
        TestAssertions::assert_json_round_trip(&service);
    }

    #[test]
    fn test_key_metadata_construction() {
        let meta = TestDataGenerator::key_metadata("rsa2048");

        assert_eq!(meta.algorithm, "rsa2048");
        assert!(meta.expires_at.is_none());
        assert!(meta.tags.contains_key("environment"));
        assert!(meta.tags.contains_key("algorithm"));
        TestAssertions::assert_recent_timestamp(&meta.created_at);
        TestAssertions::assert_json_round_trip(&meta);
    }

    #[test]
    fn test_key_metadata_with_expiration() {
        let mut meta = TestDataGenerator::key_metadata("aes256");
        let expiration = Utc::now() + chrono::Duration::hours(24);
        meta.expires_at = Some(expiration);

        assert!(meta.expires_at.is_some());
        assert!(meta.expires_at.unwrap() > Utc::now());
        TestAssertions::assert_json_round_trip(&meta);
    }

    #[test]
    fn test_key_generated_event_structure() {
        let event = TestDataGenerator::key_generated_event("aes256");

        assert_eq!(event.event_type, "key.generated");
        assert_eq!(event.algorithm, "aes256");
        assert!(event.metadata.is_some());
        TestAssertions::assert_recent_timestamp(&event.timestamp);

        // Test metadata structure
        if let Some(ref metadata) = event.metadata {
            assert_eq!(metadata["test"], true);
            assert_eq!(metadata["source"], "unit_test");
        }

        TestAssertions::assert_json_round_trip(&event);
    }

    #[test]
    fn test_broadcast_event_structure() {
        let event = TestDataGenerator::broadcast_event();

        assert_eq!(event.event_type, "broadcast.webhook");
        assert!(event.metadata.is_some());
        TestAssertions::assert_recent_timestamp(&event.timestamp);

        if let Some(ref metadata) = event.metadata {
            assert_eq!(metadata.algorithm, "aes256");
            assert!(metadata.storage_location.is_some());
            assert!(metadata.http_endpoint.is_some());

            // Test adapter info
            let adapters = &metadata.adapters;
            assert_eq!(adapters.generation, "aes256");
            assert_eq!(adapters.access_control, "lit-protocol");
            assert_eq!(adapters.storage, "console");
            assert_eq!(adapters.broadcast, "webhook");
        }

        TestAssertions::assert_json_round_trip(&event);
    }

    #[test]
    fn test_webhook_payload_variants() {
        // Test KeyGenerated variant
        let key_payload = TestDataGenerator::webhook_payload_key_generated();
        assert!(key_payload.is_key_generation_payload());
        assert!(!key_payload.is_broadcast_event());

        match &key_payload {
            WebhookPayload::KeyGenerated(event) => {
                assert_eq!(event.event_type, "key.generated");
            }
            _ => panic!("Expected KeyGenerated variant"),
        }

        // Test BroadcastEvent variant
        let broadcast_payload = TestDataGenerator::webhook_payload_broadcast_event();
        assert!(!broadcast_payload.is_key_generation_payload());
        assert!(broadcast_payload.is_broadcast_event());

        match &broadcast_payload {
            WebhookPayload::BroadcastEvent(event) => {
                assert_eq!(event.event_type, "broadcast.webhook");
            }
            _ => panic!("Expected BroadcastEvent variant"),
        }

        // Test Custom variant
        let custom_payload = TestDataGenerator::webhook_payload_custom();
        assert!(!custom_payload.is_key_generation_payload());
        assert!(!custom_payload.is_broadcast_event());

        match &custom_payload {
            WebhookPayload::Custom(value) => {
                assert_eq!(value["custom_event"], true);
                assert_eq!(value["data"], "test_data");
            }
            _ => panic!("Expected Custom variant"),
        }

        // Test serialization for all variants
        TestAssertions::assert_json_round_trip(&key_payload);
        TestAssertions::assert_json_round_trip(&broadcast_payload);
        TestAssertions::assert_json_round_trip(&custom_payload);
    }

    #[test]
    fn test_webhook_payload_untagged_serialization() {
        // Test that untagged enum serializes correctly
        let key_event = TestDataGenerator::key_generated_event("rsa2048");
        let payload = WebhookPayload::KeyGenerated(key_event);

        let json_str = serde_json::to_string(&payload).expect("Failed to serialize");
        let parsed: serde_json::Value =
            serde_json::from_str(&json_str).expect("Failed to parse JSON");

        // Should not have enum tag since it's untagged
        assert!(parsed.get("KeyGenerated").is_none());
        assert_eq!(parsed["event_type"], "key.generated");
        assert_eq!(parsed["algorithm"], "rsa2048");
    }

    #[test]
    fn test_pagination_params_default() {
        let default_params = PaginationParams::default();
        assert_eq!(default_params.offset, Some(0));
        assert_eq!(default_params.limit, Some(10));
        TestAssertions::assert_json_round_trip(&default_params);
    }

    #[test]
    fn test_pagination_params_custom() {
        let params = TestDataGenerator::pagination_params(Some(20), Some(50));
        assert_eq!(params.offset, Some(20));
        assert_eq!(params.limit, Some(50));
        TestAssertions::assert_json_round_trip(&params);

        // Test with None values
        let none_params = TestDataGenerator::pagination_params(None, None);
        assert!(none_params.offset.is_none());
        assert!(none_params.limit.is_none());
        TestAssertions::assert_json_round_trip(&none_params);
    }

    #[test]
    fn test_list_response_construction() {
        let items = vec![
            "item1".to_string(),
            "item2".to_string(),
            "item3".to_string(),
        ];
        let response = TestDataGenerator::list_response(items.clone(), 10, 0, 3);

        assert_eq!(response.items.len(), 3);
        assert_eq!(response.total, 10);
        assert_eq!(response.offset, 0);
        assert_eq!(response.limit, 3);
        assert!(response.has_more); // 0 + 3 < 10

        TestAssertions::assert_json_round_trip(&response);
    }

    #[test]
    fn test_list_response_has_more_logic() {
        // Test case where has_more should be true
        let items = vec!["a", "b", "c"];
        let response_with_more = ListResponse::new(items.clone(), 10, 0, 3);
        assert!(response_with_more.has_more);

        // Test case where has_more should be false (exact match)
        let response_exact = ListResponse::new(items.clone(), 3, 0, 3);
        assert!(!response_exact.has_more);

        // Test case where has_more should be false (offset + items >= total)
        let response_end = ListResponse::new(items.clone(), 5, 2, 3);
        assert!(!response_end.has_more); // 2 + 3 >= 5

        // Test empty items - should still show has_more if total > 0
        let empty_response = ListResponse::new(Vec::<String>::new(), 10, 0, 5);
        assert!(empty_response.has_more); // 0 + 0 < 10, so has_more = true
    }

    #[test]
    fn test_adapter_info_structure() {
        let adapters = AdapterInfo {
            generation: "rsa4096".to_string(),
            access_control: "lit-protocol".to_string(),
            storage: "lru-cache".to_string(),
            broadcast: "console".to_string(),
        };

        TestAssertions::assert_json_round_trip(&adapters);
    }

    #[test]
    fn test_broadcast_metadata_optional_fields() {
        let mut metadata = BroadcastMetadata {
            algorithm: "aes256".to_string(),
            storage_location: None,
            http_endpoint: None,
            adapters: AdapterInfo {
                generation: "aes256".to_string(),
                access_control: "lit-protocol".to_string(),
                storage: "console".to_string(),
                broadcast: "console".to_string(),
            },
        };

        // Test with None values
        assert!(metadata.storage_location.is_none());
        assert!(metadata.http_endpoint.is_none());
        TestAssertions::assert_json_round_trip(&metadata);

        // Test with Some values
        metadata.storage_location = Some("s3://bucket/path".to_string());
        metadata.http_endpoint = Some("https://api.example.com".to_string());
        assert!(metadata.storage_location.is_some());
        assert!(metadata.http_endpoint.is_some());
        TestAssertions::assert_json_round_trip(&metadata);
    }

    #[test]
    fn test_complex_nested_serialization() {
        // Test complex nested structure serialization
        let broadcast_event = BroadcastEvent {
            event_type: "complex.test".to_string(),
            key_id: Uuid::new_v4(),
            timestamp: Utc::now(),
            metadata: Some(BroadcastMetadata {
                algorithm: "ed25519".to_string(),
                storage_location: Some("distributed://cluster/shard-1".to_string()),
                http_endpoint: Some("https://webhooks.example.com/events".to_string()),
                adapters: AdapterInfo {
                    generation: "ed25519".to_string(),
                    access_control: "custom-tee".to_string(),
                    storage: "distributed".to_string(),
                    broadcast: "multi-webhook".to_string(),
                },
            }),
        };

        let payload = WebhookPayload::BroadcastEvent(broadcast_event);
        TestAssertions::assert_json_round_trip(&payload);
    }
}
