use super::super::{AdapterError, BaseAdapter, EncryptedKey, StorageAdapter};
use async_trait::async_trait;
use lru::LruCache;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub struct LruCacheAdapter {
    name: String,
    cache: Arc<Mutex<LruCache<Uuid, EncryptedKey>>>,
}

impl LruCacheAdapter {
    pub fn new(config: &crate::config::Config) -> Result<Self, AdapterError> {
        let capacity = config.storage_capacity.unwrap_or(100) as usize;

        if capacity == 0 {
            return Err(AdapterError::Configuration(
                "LRU cache capacity must be greater than 0".to_string(),
            ));
        }

        let cache = LruCache::new(
            NonZeroUsize::new(capacity)
                .ok_or_else(|| AdapterError::Configuration("Invalid capacity".to_string()))?,
        );

        Ok(Self {
            name: "lru-cache".to_string(),
            cache: Arc::new(Mutex::new(cache)),
        })
    }
}

#[async_trait]
impl BaseAdapter for LruCacheAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    async fn initialize(&mut self) -> Result<(), AdapterError> {
        let cache = self
            .cache
            .lock()
            .map_err(|_| AdapterError::Configuration("Failed to lock cache mutex".to_string()))?;

        tracing::info!(
            "LRU cache storage adapter initialized with capacity: {}",
            cache.cap()
        );
        Ok(())
    }

    async fn health_check(&self) -> Result<(), AdapterError> {
        // Try to access the cache to ensure it's working
        let _cache = self
            .cache
            .lock()
            .map_err(|_| AdapterError::HealthCheck("Failed to access cache".to_string()))?;
        Ok(())
    }
}

#[async_trait]
impl StorageAdapter for LruCacheAdapter {
    async fn store(&self, encrypted_key: &EncryptedKey) -> Result<(), AdapterError> {
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| AdapterError::Storage("Failed to lock cache for storage".to_string()))?;

        cache.put(encrypted_key.id, encrypted_key.clone());

        tracing::debug!("Stored encrypted key {} in LRU cache", encrypted_key.id);
        Ok(())
    }

    async fn retrieve(&self, key_id: &Uuid) -> Result<Option<EncryptedKey>, AdapterError> {
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| AdapterError::Storage("Failed to lock cache for retrieval".to_string()))?;

        Ok(cache.get(key_id).cloned())
    }

    async fn list(
        &self,
        offset: Option<usize>,
        limit: Option<usize>,
    ) -> Result<Vec<EncryptedKey>, AdapterError> {
        let cache = self
            .cache
            .lock()
            .map_err(|_| AdapterError::Storage("Failed to lock cache for listing".to_string()))?;

        let mut keys: Vec<EncryptedKey> = cache.iter().map(|(_, key)| key.clone()).collect();

        keys.sort_by(|a, b| b.created_at.cmp(&a.created_at)); // Most recent first

        let start = offset.unwrap_or(0);
        let end = if let Some(limit) = limit {
            std::cmp::min(start + limit, keys.len())
        } else {
            keys.len()
        };

        if start >= keys.len() {
            Ok(vec![])
        } else {
            Ok(keys[start..end].to_vec())
        }
    }

    async fn delete(&self, key_id: &Uuid) -> Result<bool, AdapterError> {
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| AdapterError::Storage("Failed to lock cache for deletion".to_string()))?;

        Ok(cache.pop(key_id).is_some())
    }
}
