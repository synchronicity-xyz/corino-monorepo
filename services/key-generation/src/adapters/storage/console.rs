use super::super::{AdapterError, BaseAdapter, EncryptedKey, StorageAdapter};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub struct ConsoleAdapter {
    name: String,
    keys: Arc<Mutex<HashMap<Uuid, EncryptedKey>>>, // Thread-safe in-memory storage
}

impl ConsoleAdapter {
    pub fn new(_config: &crate::config::Config) -> Result<Self, AdapterError> {
        Ok(Self {
            name: "console".to_string(),
            keys: Arc::new(Mutex::new(HashMap::new())),
        })
    }
}

#[async_trait]
impl BaseAdapter for ConsoleAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    async fn initialize(&mut self) -> Result<(), AdapterError> {
        tracing::info!("Console storage adapter initialized - keys will be logged to console");
        Ok(())
    }

    async fn health_check(&self) -> Result<(), AdapterError> {
        Ok(()) // Console is always healthy
    }
}

#[async_trait]
impl StorageAdapter for ConsoleAdapter {
    async fn store(&self, encrypted_key: &EncryptedKey) -> Result<(), AdapterError> {
        tracing::info!("=== ENCRYPTED KEY STORED ===");
        tracing::info!("Key ID: {}", encrypted_key.id);
        tracing::info!("Algorithm: {}", encrypted_key.algorithm);
        tracing::info!("Lit Network: {}", encrypted_key.lit_network);
        tracing::info!("Created At: {}", encrypted_key.created_at);
        tracing::info!("Encrypted Data: {}", encrypted_key.encrypted_data);
        tracing::info!(
            "Access Control Conditions: {}",
            serde_json::to_string_pretty(&encrypted_key.access_control_conditions)
                .unwrap_or_else(|_| "Invalid JSON".to_string())
        );
        if !encrypted_key.metadata.is_empty() {
            tracing::info!(
                "Metadata: {}",
                serde_json::to_string_pretty(&encrypted_key.metadata)
                    .unwrap_or_else(|_| "Invalid JSON".to_string())
            );
        }
        tracing::info!("============================");

        // Also store in memory for retrieval
        let mut keys = self
            .keys
            .lock()
            .map_err(|_| AdapterError::Storage("Failed to lock keys storage".to_string()))?;
        keys.insert(encrypted_key.id, encrypted_key.clone());

        Ok(())
    }

    async fn retrieve(&self, key_id: &Uuid) -> Result<Option<EncryptedKey>, AdapterError> {
        let keys = self
            .keys
            .lock()
            .map_err(|_| AdapterError::Storage("Failed to lock keys storage".to_string()))?;
        Ok(keys.get(key_id).cloned())
    }

    async fn list(
        &self,
        offset: Option<usize>,
        limit: Option<usize>,
    ) -> Result<Vec<EncryptedKey>, AdapterError> {
        let keys = self
            .keys
            .lock()
            .map_err(|_| AdapterError::Storage("Failed to lock keys storage".to_string()))?;

        let mut keys_vec: Vec<EncryptedKey> = keys.values().cloned().collect();
        keys_vec.sort_by(|a, b| b.created_at.cmp(&a.created_at)); // Most recent first

        let start = offset.unwrap_or(0);
        let end = if let Some(limit) = limit {
            std::cmp::min(start + limit, keys_vec.len())
        } else {
            keys_vec.len()
        };

        if start >= keys_vec.len() {
            Ok(vec![])
        } else {
            Ok(keys_vec[start..end].to_vec())
        }
    }

    async fn delete(&self, key_id: &Uuid) -> Result<bool, AdapterError> {
        let mut keys = self
            .keys
            .lock()
            .map_err(|_| AdapterError::Storage("Failed to lock keys storage".to_string()))?;
        Ok(keys.remove(key_id).is_some())
    }
}
