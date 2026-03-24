use super::super::{AdapterError, BaseAdapter, GeneratedKey, GenerationAdapter};
use async_trait::async_trait;
use base64::{engine::general_purpose, Engine as _};
use chrono::Utc;
use ring::rand::SecureRandom;
use std::collections::HashMap;
use uuid::Uuid;

pub struct Aes256Adapter {
    name: String,
    key_size: u32,
    supported_algorithms: Vec<String>,
}

impl Aes256Adapter {
    pub fn new(config: &crate::config::Config) -> Result<Self, AdapterError> {
        let key_size = config.generation_keysize.unwrap_or(256);

        // Validate key size
        if ![128, 192, 256].contains(&key_size) {
            return Err(AdapterError::Configuration(format!(
                "Invalid AES key size: {}. Must be 128, 192, or 256",
                key_size
            )));
        }

        Ok(Self {
            name: "aes256".to_string(),
            key_size,
            supported_algorithms: vec![
                "aes256".to_string(),
                "aes-256-gcm".to_string(),
                "aes192".to_string(),
                "aes-192-gcm".to_string(),
                "aes128".to_string(),
                "aes-128-gcm".to_string(),
            ],
        })
    }

    fn generate_random_key(&self, size_bits: u32) -> Result<Vec<u8>, AdapterError> {
        let size_bytes = (size_bits / 8) as usize;
        let mut key = vec![0u8; size_bytes];

        let rng = ring::rand::SystemRandom::new();
        rng.fill(&mut key).map_err(|e| {
            AdapterError::Generation(format!("Failed to generate random key: {:?}", e))
        })?;

        Ok(key)
    }

    fn get_key_size_from_algorithm(&self, algorithm: &str) -> u32 {
        match algorithm {
            "aes128" | "aes-128-gcm" => 128,
            "aes192" | "aes-192-gcm" => 192,
            "aes256" | "aes-256-gcm" => 256,
            _ => self.key_size, // Default to configured size
        }
    }
}

#[async_trait]
impl BaseAdapter for Aes256Adapter {
    fn name(&self) -> &str {
        &self.name
    }

    async fn initialize(&mut self) -> Result<(), AdapterError> {
        // Test that we can generate a key
        let test_key = self.generate_random_key(256)?;
        if test_key.len() != 32 {
            return Err(AdapterError::Configuration(
                "Failed to generate test AES key".to_string(),
            ));
        }
        Ok(())
    }

    async fn health_check(&self) -> Result<(), AdapterError> {
        // Simple health check - try to generate a small key
        self.generate_random_key(128).map(|_| ())
    }
}

#[async_trait]
impl GenerationAdapter for Aes256Adapter {
    fn supported_algorithms(&self) -> Vec<String> {
        self.supported_algorithms.clone()
    }

    async fn generate_key(
        &self,
        algorithm: &str,
        _options: Option<HashMap<String, serde_json::Value>>,
    ) -> Result<GeneratedKey, AdapterError> {
        // Validate algorithm
        if !self.supported_algorithms.contains(&algorithm.to_string()) {
            return Err(AdapterError::Generation(format!(
                "Unsupported algorithm: {}. Supported: {:?}",
                algorithm, self.supported_algorithms
            )));
        }

        let key_size = self.get_key_size_from_algorithm(algorithm);
        let key_bytes = self.generate_random_key(key_size)?;

        let mut metadata = HashMap::new();
        metadata.insert(
            "key_type".to_string(),
            serde_json::Value::String("symmetric".to_string()),
        );
        metadata.insert(
            "cipher_mode".to_string(),
            serde_json::Value::String(if algorithm.contains("gcm") {
                "GCM".to_string()
            } else {
                "CBC".to_string()
            }),
        );

        Ok(GeneratedKey {
            id: Uuid::new_v4(),
            algorithm: algorithm.to_string(),
            key: general_purpose::STANDARD.encode(&key_bytes),
            size: Some(key_size),
            public_key: None,  // Symmetric keys don't have public keys
            private_key: None, // Symmetric keys don't have private keys
            metadata,
            created_at: Utc::now(),
        })
    }

    async fn validate_key(&self, key: &GeneratedKey) -> Result<bool, AdapterError> {
        // Validate the key structure
        if key.key.is_empty() {
            return Ok(false);
        }

        // Validate algorithm is supported
        if !self.supported_algorithms.contains(&key.algorithm) {
            return Ok(false);
        }

        // Decode and validate key length
        let key_bytes = general_purpose::STANDARD
            .decode(&key.key)
            .map_err(|_| AdapterError::Validation("Invalid base64 key encoding".to_string()))?;

        let expected_size = if let Some(size) = key.size {
            size / 8
        } else {
            self.get_key_size_from_algorithm(&key.algorithm) / 8
        };

        if key_bytes.len() != expected_size as usize {
            return Ok(false);
        }

        // Additional validation: ensure key is not all zeros
        if key_bytes.iter().all(|&b| b == 0) {
            return Ok(false);
        }

        Ok(true)
    }
}
