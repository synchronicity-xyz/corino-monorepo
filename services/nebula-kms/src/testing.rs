//! Testing utilities and helpers for Nebula KMS services
//!
//! This module provides shared testing infrastructure including:
//! - Environment validation helpers for real service integration
//! - Service initialization helpers with proper error handling  
//! - Test data generators for common types
//! - Conditional test execution based on service availability

use crate::{
    errors::{NebulaError, NebulaResult},
    types::*,
};
use chrono::{DateTime, Utc};
use serde_json::json;
use std::collections::HashMap;
use std::env;
use uuid::Uuid;

/// Environment validation for real service testing
pub struct TestEnvironment {
    pub has_lit_credentials: bool,
    pub has_dstack_credentials: bool,
    pub lit_network: Option<String>,
    pub chain: Option<String>,
}

impl TestEnvironment {
    /// Check if environment has required credentials for real service testing
    pub fn check() -> Self {
        let has_lit_credentials = env::var("LIT_NETWORK").is_ok()
            && (env::var("PKP_PUBLIC_KEY").is_ok() || env::var("ETHEREUM_PRIVATE_KEY").is_ok());

        let has_dstack_credentials = env::var("DSTACK_KEY_ID").is_ok()
            && env::var("DSTACK_URL")
                .unwrap_or_default()
                .contains("dstack.sock");

        Self {
            has_lit_credentials,
            has_dstack_credentials,
            lit_network: env::var("LIT_NETWORK").ok(),
            chain: env::var("CHAIN").ok(),
        }
    }

    /// Skip test if real service credentials are not available
    pub fn skip_if_no_lit_credentials(&self, test_name: &str) -> NebulaResult<()> {
        if !self.has_lit_credentials {
            println!("⏭️  Skipping {} - no Lit Protocol credentials", test_name);
            return Err(NebulaError::configuration(
                "Missing Lit credentials for test",
            ));
        }
        Ok(())
    }

    /// Skip test if real Dstack credentials are not available
    pub fn skip_if_no_dstack_credentials(&self, test_name: &str) -> NebulaResult<()> {
        if !self.has_dstack_credentials {
            println!("⏭️  Skipping {} - no Dstack credentials", test_name);
            return Err(NebulaError::configuration(
                "Missing Dstack credentials for test",
            ));
        }
        Ok(())
    }
}

/// Test data generators for common types
pub struct TestDataGenerator;

impl TestDataGenerator {
    /// Generate a test HealthStatus
    pub fn health_status(adapter_name: &str, adapter_type: &str, healthy: bool) -> HealthStatus {
        HealthStatus {
            adapter_name: adapter_name.to_string(),
            adapter_type: adapter_type.to_string(),
            status: if healthy { "healthy" } else { "unhealthy" }.to_string(),
            last_check: Utc::now(),
            error: if healthy {
                None
            } else {
                Some("Test error".to_string())
            },
        }
    }

    /// Generate a test ServiceStatus
    pub fn service_status(service_name: &str, version: &str) -> ServiceStatus {
        ServiceStatus {
            service_name: service_name.to_string(),
            version: version.to_string(),
            status: "running".to_string(),
            uptime: 3600, // 1 hour
            components: vec![
                Self::health_status("generation", "aes256", true),
                Self::health_status("storage", "console", true),
            ],
            timestamp: Utc::now(),
        }
    }

    /// Generate a test KeyMetadata
    pub fn key_metadata(algorithm: &str) -> KeyMetadata {
        let mut tags = HashMap::new();
        tags.insert("environment".to_string(), "test".to_string());
        tags.insert("algorithm".to_string(), algorithm.to_string());

        KeyMetadata {
            id: Uuid::new_v4(),
            algorithm: algorithm.to_string(),
            created_at: Utc::now(),
            expires_at: None,
            tags,
        }
    }

    /// Generate a test KeyGeneratedEvent
    pub fn key_generated_event(algorithm: &str) -> KeyGeneratedEvent {
        KeyGeneratedEvent {
            event_type: "key.generated".to_string(),
            key_id: Uuid::new_v4(),
            algorithm: algorithm.to_string(),
            timestamp: Utc::now(),
            metadata: Some(json!({
                "test": true,
                "source": "unit_test"
            })),
        }
    }

    /// Generate a test BroadcastEvent
    pub fn broadcast_event() -> BroadcastEvent {
        BroadcastEvent {
            event_type: "broadcast.webhook".to_string(),
            key_id: Uuid::new_v4(),
            timestamp: Utc::now(),
            metadata: Some(BroadcastMetadata {
                algorithm: "aes256".to_string(),
                storage_location: Some("test-storage".to_string()),
                http_endpoint: Some("http://localhost:3000".to_string()),
                adapters: AdapterInfo {
                    generation: "aes256".to_string(),
                    access_control: "lit-protocol".to_string(),
                    storage: "console".to_string(),
                    broadcast: "webhook".to_string(),
                },
            }),
        }
    }

    /// Generate test WebhookPayload variants
    pub fn webhook_payload_key_generated() -> WebhookPayload {
        WebhookPayload::KeyGenerated(Self::key_generated_event("aes256"))
    }

    pub fn webhook_payload_broadcast_event() -> WebhookPayload {
        WebhookPayload::BroadcastEvent(Self::broadcast_event())
    }

    pub fn webhook_payload_custom() -> WebhookPayload {
        WebhookPayload::Custom(json!({
            "custom_event": true,
            "data": "test_data"
        }))
    }

    /// Generate test PaginationParams
    pub fn pagination_params(offset: Option<usize>, limit: Option<usize>) -> PaginationParams {
        PaginationParams { offset, limit }
    }

    /// Generate test ListResponse
    pub fn list_response<T>(
        items: Vec<T>,
        total: usize,
        offset: usize,
        limit: usize,
    ) -> ListResponse<T> {
        ListResponse::new(items, total, offset, limit)
    }
}

/// Test environment variable helpers
pub struct TestEnvHelper;

impl TestEnvHelper {
    /// Set a test environment variable
    pub fn set_test_var(key: &str, value: &str) {
        env::set_var(key, value);
    }

    /// Remove a test environment variable
    pub fn remove_test_var(key: &str) {
        env::remove_var(key);
    }

    /// Set up a minimal test environment for Lit Protocol
    pub fn setup_minimal_lit_env() {
        Self::set_test_var("LIT_NETWORK", "datil-dev");
        Self::set_test_var("CHAIN", "sepolia");
        Self::set_test_var(
            "ACCESS_CONTROL_CONTRACT_ADDRESS",
            "0x1234567890123456789012345678901234567890",
        );
        Self::set_test_var("ACCESS_CONTROL_FUNCTION_NAME", "isTeeActive");
        Self::set_test_var("ACCESS_CONTROL_EXPECTED_VALUE", "true");
        Self::set_test_var("ACCESS_CONTROL_CHAIN", "sepolia");
    }

    /// Set up a minimal test environment for Dstack
    pub fn setup_minimal_dstack_env() {
        Self::set_test_var("DSTACK_KEY_ID", "test-key");
        Self::set_test_var("DSTACK_URL", "/tmp/test-dstack.sock");
    }

    /// Clean up all test environment variables
    pub fn cleanup_test_env() {
        let test_vars = [
            "LIT_NETWORK",
            "CHAIN",
            "ACCESS_CONTROL_CONTRACT_ADDRESS",
            "ACCESS_CONTROL_FUNCTION_NAME",
            "ACCESS_CONTROL_EXPECTED_VALUE",
            "ACCESS_CONTROL_CHAIN",
            "DSTACK_KEY_ID",
            "DSTACK_URL",
            "TEST_VAR",
            "TEST_NUMBER",
            "TEST_BOOL",
        ];

        for var in &test_vars {
            Self::remove_test_var(var);
        }
    }
}

/// Common test assertion helpers
pub struct TestAssertions;

impl TestAssertions {
    /// Assert that a timestamp is recent (within last 5 seconds)
    pub fn assert_recent_timestamp(timestamp: &DateTime<Utc>) {
        let now = Utc::now();
        let diff = now.signed_duration_since(*timestamp);
        assert!(
            diff.num_seconds() >= 0 && diff.num_seconds() <= 5,
            "Timestamp {} is not recent (diff: {} seconds)",
            timestamp,
            diff.num_seconds()
        );
    }

    /// Assert that two UUIDs are different
    pub fn assert_different_uuids(uuid1: &Uuid, uuid2: &Uuid) {
        assert_ne!(uuid1, uuid2, "UUIDs should be different");
    }

    /// Assert that a result is an error with specific error type
    pub fn assert_nebula_error_type<T>(result: &NebulaResult<T>, expected_contains: &str) {
        match result {
            Err(err) => assert!(
                err.to_string().contains(expected_contains),
                "Error '{}' does not contain '{}'",
                err,
                expected_contains
            ),
            Ok(_) => panic!("Expected error but got success"),
        }
    }

    /// Assert that a JSON serialization round-trip works
    pub fn assert_json_round_trip<T>(original: &T)
    where
        T: serde::Serialize + for<'de> serde::Deserialize<'de> + std::fmt::Debug + PartialEq,
    {
        let json_str = serde_json::to_string(original).expect("Failed to serialize to JSON");
        let deserialized: T =
            serde_json::from_str(&json_str).expect("Failed to deserialize from JSON");
        assert_eq!(original, &deserialized, "JSON round-trip failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_environment_check() {
        let env = TestEnvironment::check();
        // Just ensure it doesn't panic - actual values depend on test environment
        println!(
            "Environment check: lit={}, dstack={}",
            env.has_lit_credentials, env.has_dstack_credentials
        );
    }

    #[test]
    fn test_data_generators() {
        let health = TestDataGenerator::health_status("test", "adapter", true);
        assert_eq!(health.adapter_name, "test");
        assert_eq!(health.status, "healthy");
        TestAssertions::assert_recent_timestamp(&health.last_check);

        let service = TestDataGenerator::service_status("test-service", "1.0.0");
        assert_eq!(service.service_name, "test-service");
        assert_eq!(service.components.len(), 2);

        let key_meta = TestDataGenerator::key_metadata("aes256");
        assert_eq!(key_meta.algorithm, "aes256");
        assert!(key_meta.tags.contains_key("environment"));
    }

    #[test]
    fn test_webhook_payload_detection() {
        let key_gen = TestDataGenerator::webhook_payload_key_generated();
        assert!(key_gen.is_key_generation_payload());
        assert!(!key_gen.is_broadcast_event());

        let broadcast = TestDataGenerator::webhook_payload_broadcast_event();
        assert!(!broadcast.is_key_generation_payload());
        assert!(broadcast.is_broadcast_event());

        let custom = TestDataGenerator::webhook_payload_custom();
        assert!(!custom.is_key_generation_payload());
        assert!(!custom.is_broadcast_event());
    }

    #[test]
    fn test_env_helper() {
        TestEnvHelper::cleanup_test_env();

        TestEnvHelper::set_test_var("TEST_VAR", "test_value");
        assert_eq!(env::var("TEST_VAR").unwrap(), "test_value");

        TestEnvHelper::remove_test_var("TEST_VAR");
        assert!(env::var("TEST_VAR").is_err());
    }

    #[test]
    fn test_assertions() {
        let now = Utc::now();
        TestAssertions::assert_recent_timestamp(&now);

        let uuid1 = Uuid::new_v4();
        let uuid2 = Uuid::new_v4();
        TestAssertions::assert_different_uuids(&uuid1, &uuid2);

        let error_result: NebulaResult<()> = Err(NebulaError::configuration("test error"));
        TestAssertions::assert_nebula_error_type(&error_result, "test error");
    }
}
