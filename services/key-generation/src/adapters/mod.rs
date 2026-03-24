pub mod access_control;
pub mod broadcast;
pub mod generation;
pub mod storage;

use anyhow::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use uuid::Uuid;

// Re-export shared types from nebula-kms
pub use nebula_kms::types::{
    AdapterInfo, BroadcastEvent, BroadcastMetadata, EncryptedKey, GeneratedKey, HealthStatus,
};

// Error types for different adapter operations
#[derive(thiserror::Error, Debug)]
pub enum AdapterError {
    #[error("Configuration error: {0}")]
    Configuration(String),

    #[error("Generation error: {0}")]
    Generation(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Encryption error: {0}")]
    Encryption(String),

    #[error("Decryption error: {0}")]
    Decryption(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Broadcast error: {0}")]
    Broadcast(String),

    #[error("Health check failed: {0}")]
    HealthCheck(String),
}

// Base trait for all adapters
#[async_trait]
pub trait BaseAdapter: Send + Sync {
    fn name(&self) -> &str;
    async fn initialize(&mut self) -> Result<(), AdapterError>;
    async fn health_check(&self) -> Result<(), AdapterError>;
}

// Generation adapter trait
#[async_trait]
pub trait GenerationAdapter: BaseAdapter {
    fn supported_algorithms(&self) -> Vec<String>;

    async fn generate_key(
        &self,
        algorithm: &str,
        options: Option<HashMap<String, serde_json::Value>>,
    ) -> Result<GeneratedKey, AdapterError>;

    async fn validate_key(&self, key: &GeneratedKey) -> Result<bool, AdapterError>;
}

// Access control adapter trait
#[async_trait]
pub trait AccessControlAdapter: BaseAdapter {
    async fn encrypt_key(
        &self,
        key: &GeneratedKey,
        conditions: Option<serde_json::Value>,
    ) -> Result<EncryptedKey, AdapterError>;
}

// Storage adapter trait
#[async_trait]
pub trait StorageAdapter: BaseAdapter + Send + Sync {
    async fn store(&self, encrypted_key: &EncryptedKey) -> Result<(), AdapterError>;

    async fn retrieve(&self, key_id: &Uuid) -> Result<Option<EncryptedKey>, AdapterError>;

    async fn list(
        &self,
        offset: Option<usize>,
        limit: Option<usize>,
    ) -> Result<Vec<EncryptedKey>, AdapterError>;

    async fn delete(&self, key_id: &Uuid) -> Result<bool, AdapterError>;
}

// Broadcast adapter trait
#[async_trait]
pub trait BroadcastAdapter: BaseAdapter {
    async fn broadcast(&self, event: &BroadcastEvent) -> Result<(), AdapterError>;

    async fn add_subscriber(&self, endpoint: &str) -> Result<(), AdapterError>;

    async fn remove_subscriber(&self, endpoint: &str) -> Result<(), AdapterError>;

    fn get_subscribers(&self) -> Vec<String>;
}

// Utility functions for creating adapters
pub fn create_generation_adapter(
    adapter_name: &str,
    config: &crate::config::Config,
) -> Result<Box<dyn GenerationAdapter>, AdapterError> {
    match adapter_name {
        "aes256" => Ok(Box::new(generation::Aes256Adapter::new(config)?)),
        "rsa" => Ok(Box::new(generation::RsaAdapter::new(config)?)),
        "libsodium" => Ok(Box::new(generation::LibSodiumAdapter::new(config))),
        _ => Err(AdapterError::Configuration(format!(
            "Unknown generation adapter: {}",
            adapter_name
        ))),
    }
}

pub fn create_access_control_adapter(
    adapter_name: &str,
    config: &crate::config::Config,
) -> Result<Box<dyn AccessControlAdapter>, AdapterError> {
    // Check if mock mode is enabled (overrides adapter selection)
    if config.use_mock_lit_protocol {
        tracing::info!("Using MockLitProtocolAdapter (USE_MOCK_LIT_PROTOCOL=true)");
        return Ok(Box::new(access_control::MockLitProtocolAdapter::new(
            config,
        )?));
    }

    match adapter_name {
        "lit-protocol" => Ok(Box::new(access_control::LitProtocolAdapter::new(config)?)),
        "mock-lit-protocol" => Ok(Box::new(access_control::MockLitProtocolAdapter::new(
            config,
        )?)),
        _ => Err(AdapterError::Configuration(format!(
            "Unknown access control adapter: {}. Supported: lit-protocol, mock-lit-protocol",
            adapter_name
        ))),
    }
}

pub fn create_storage_adapter(
    adapter_name: &str,
    config: &crate::config::Config,
) -> Result<Box<dyn StorageAdapter>, AdapterError> {
    match adapter_name {
        "console" => Ok(Box::new(storage::ConsoleAdapter::new(config)?)),
        "lru-cache" => Ok(Box::new(storage::LruCacheAdapter::new(config)?)),
        _ => Err(AdapterError::Configuration(format!(
            "Unknown storage adapter: {}",
            adapter_name
        ))),
    }
}

pub fn create_broadcast_adapter(
    adapter_name: &str,
    config: &crate::config::Config,
) -> Result<Box<dyn BroadcastAdapter>, AdapterError> {
    match adapter_name {
        "console" => Ok(Box::new(broadcast::ConsoleAdapter::new(config)?)),
        "webhook" => Ok(Box::new(broadcast::WebhookAdapter::new(config)?)),
        _ => Err(AdapterError::Configuration(format!(
            "Unknown broadcast adapter: {}",
            adapter_name
        ))),
    }
}
