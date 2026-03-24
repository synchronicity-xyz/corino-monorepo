use async_trait::async_trait;
use base64::{engine::general_purpose, Engine as _};
use chrono::Utc;
use libsodium_rs::{crypto_box, crypto_sign};
use serde_json;
use std::collections::HashMap;
use uuid::Uuid;

use crate::adapters::{AdapterError, BaseAdapter, GeneratedKey, GenerationAdapter};

pub struct LibSodiumAdapter {
    name: String,
    supported_algorithms: Vec<String>,
}

impl LibSodiumAdapter {
    pub fn new(_config: &crate::config::Config) -> Self {
        Self {
            name: "libsodium".to_string(),
            supported_algorithms: vec![
                "x25519".to_string(),
                "ed25519".to_string(),
                "curve25519box".to_string(),
            ],
        }
    }

    fn generate_x25519_keypair(&self) -> Result<(Vec<u8>, Vec<u8>), AdapterError> {
        let _ = libsodium_rs::ensure_init();
        let keypair = crypto_box::KeyPair::generate();
        Ok((
            keypair.secret_key.as_bytes().to_vec(),
            keypair.public_key.as_bytes().to_vec(),
        ))
    }

    fn generate_ed25519_keypair(&self) -> Result<(Vec<u8>, Vec<u8>), AdapterError> {
        let _ = libsodium_rs::ensure_init();
        let keypair = crypto_sign::KeyPair::generate().map_err(|e| {
            AdapterError::Generation(format!("Failed to generate Ed25519 keypair: {:?}", e))
        })?;
        Ok((
            keypair.secret_key.as_bytes().to_vec(),
            keypair.public_key.as_bytes().to_vec(),
        ))
    }

    fn validate_x25519_keypair(
        &self,
        private_key: &[u8],
        public_key: &[u8],
    ) -> Result<bool, AdapterError> {
        // Basic length validation
        if private_key.len() != crypto_box::SECRETKEYBYTES {
            return Err(AdapterError::Validation(format!(
                "Invalid X25519 private key length: expected {}, got {}",
                crypto_box::SECRETKEYBYTES,
                private_key.len()
            )));
        }
        if public_key.len() != crypto_box::PUBLICKEYBYTES {
            return Err(AdapterError::Validation(format!(
                "Invalid X25519 public key length: expected {}, got {}",
                crypto_box::PUBLICKEYBYTES,
                public_key.len()
            )));
        }

        // Security checks: reject zero keys
        if private_key.iter().all(|&b| b == 0) {
            return Err(AdapterError::Validation(
                "X25519 private key cannot be all zeros".to_string(),
            ));
        }
        if public_key.iter().all(|&b| b == 0) {
            return Err(AdapterError::Validation(
                "X25519 public key cannot be all zeros".to_string(),
            ));
        }

        // Cryptographic validation: Try to create valid key objects
        // This validates that the keys are properly formatted for libsodium operations
        match crypto_box::SecretKey::from_bytes(private_key) {
            Ok(_secret_key) => {
                match crypto_box::PublicKey::from_bytes(public_key) {
                    Ok(_public_key_obj) => {
                        // Both keys are valid libsodium objects - this is sufficient validation
                        // The libsodium library itself validates the key format and mathematical properties
                        Ok(true)
                    }
                    Err(e) => Err(AdapterError::Validation(format!(
                        "Invalid X25519 public key format: {:?}",
                        e
                    ))),
                }
            }
            Err(e) => Err(AdapterError::Validation(format!(
                "Invalid X25519 private key format: {:?}",
                e
            ))),
        }
    }

    fn validate_ed25519_keypair(
        &self,
        private_key: &[u8],
        public_key: &[u8],
    ) -> Result<bool, AdapterError> {
        // Basic length validation
        if private_key.len() != crypto_sign::SECRETKEYBYTES {
            return Err(AdapterError::Validation(format!(
                "Invalid Ed25519 private key length: expected {}, got {}",
                crypto_sign::SECRETKEYBYTES,
                private_key.len()
            )));
        }
        if public_key.len() != crypto_sign::PUBLICKEYBYTES {
            return Err(AdapterError::Validation(format!(
                "Invalid Ed25519 public key length: expected {}, got {}",
                crypto_sign::PUBLICKEYBYTES,
                public_key.len()
            )));
        }

        // Security checks: reject zero keys
        if private_key.iter().all(|&b| b == 0) {
            return Err(AdapterError::Validation(
                "Ed25519 private key cannot be all zeros".to_string(),
            ));
        }
        if public_key.iter().all(|&b| b == 0) {
            return Err(AdapterError::Validation(
                "Ed25519 public key cannot be all zeros".to_string(),
            ));
        }

        // Cryptographic validation: Try to create key objects and perform sign/verify test
        match crypto_sign::SecretKey::from_bytes(private_key) {
            Ok(secret_key_obj) => {
                match crypto_sign::PublicKey::from_bytes(public_key) {
                    Ok(public_key_obj) => {
                        // First validate that the public key matches the private key
                        match crypto_sign::PublicKey::from_secret_key(&secret_key_obj) {
                            Ok(derived_public) => {
                                if derived_public.as_bytes() != public_key {
                                    return Err(AdapterError::Validation(
                                        "Ed25519 public key does not match the private key"
                                            .to_string(),
                                    ));
                                }
                            }
                            Err(e) => {
                                return Err(AdapterError::Validation(format!(
                                    "Failed to derive Ed25519 public key: {:?}",
                                    e
                                )));
                            }
                        }

                        // Additional validation: perform a sign/verify test
                        let test_message = b"libsodium keypair validation test";

                        match crypto_sign::sign_detached(test_message, &secret_key_obj) {
                            Ok(signature) => {
                                // Verify the signature with the provided public key
                                if crypto_sign::verify_detached(
                                    &signature,
                                    test_message,
                                    &public_key_obj,
                                ) {
                                    Ok(true)
                                } else {
                                    Err(AdapterError::Validation(
                                        "Ed25519 keypair failed sign/verify test".to_string(),
                                    ))
                                }
                            }
                            Err(e) => Err(AdapterError::Validation(format!(
                                "Failed to sign with Ed25519 private key: {:?}",
                                e
                            ))),
                        }
                    }
                    Err(e) => Err(AdapterError::Validation(format!(
                        "Invalid Ed25519 public key format: {:?}",
                        e
                    ))),
                }
            }
            Err(e) => Err(AdapterError::Validation(format!(
                "Invalid Ed25519 private key format: {:?}",
                e
            ))),
        }
    }
}

#[async_trait]
impl BaseAdapter for LibSodiumAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    async fn initialize(&mut self) -> Result<(), AdapterError> {
        for algorithm in &self.supported_algorithms {
            let test_key = self.generate_key(algorithm, None).await?;
            self.validate_key(&test_key).await?;
        }
        Ok(())
    }

    async fn health_check(&self) -> Result<(), AdapterError> {
        let test_key = self.generate_key("x25519", None).await?;
        if !self.validate_key(&test_key).await? {
            return Err(AdapterError::Generation(
                "Health check failed: generated invalid key".to_string(),
            ));
        }
        Ok(())
    }
}

#[async_trait]
impl GenerationAdapter for LibSodiumAdapter {
    fn supported_algorithms(&self) -> Vec<String> {
        self.supported_algorithms.clone()
    }

    async fn generate_key(
        &self,
        algorithm: &str,
        options: Option<HashMap<String, serde_json::Value>>,
    ) -> Result<GeneratedKey, AdapterError> {
        let algorithm_lower = algorithm.to_lowercase();
        let (private_key_bytes, public_key_bytes) = match algorithm_lower.as_str() {
            "x25519" | "curve25519box" => self.generate_x25519_keypair()?,
            "ed25519" => self.generate_ed25519_keypair()?,
            _ => {
                return Err(AdapterError::Configuration(format!(
                    "Unsupported algorithm: {}",
                    algorithm
                )))
            }
        };

        let private_key_b64 = general_purpose::STANDARD.encode(&private_key_bytes);
        let public_key_b64 = general_purpose::STANDARD.encode(&public_key_bytes);

        let mut metadata = HashMap::new();
        metadata.insert(
            "algorithm".to_string(),
            serde_json::Value::String(algorithm.to_string()),
        );
        metadata.insert(
            "key_size".to_string(),
            serde_json::Value::Number(serde_json::Number::from(private_key_bytes.len())),
        );

        if let Some(opts) = options {
            for (key, value) in opts {
                metadata.insert(key, value);
            }
        }

        Ok(GeneratedKey {
            id: Uuid::new_v4(),
            algorithm: algorithm.to_string(),
            key: private_key_b64.clone(),
            size: Some(private_key_bytes.len() as u32),
            public_key: Some(public_key_b64),
            private_key: Some(private_key_b64),
            metadata,
            created_at: Utc::now(),
        })
    }

    async fn validate_key(&self, key: &GeneratedKey) -> Result<bool, AdapterError> {
        let private_key_bytes = general_purpose::STANDARD
            .decode(
                &key.private_key
                    .as_ref()
                    .ok_or_else(|| AdapterError::Validation("Missing private key".to_string()))?,
            )
            .map_err(|e| AdapterError::Validation(format!("Invalid base64 private key: {}", e)))?;

        let public_key_bytes = general_purpose::STANDARD
            .decode(
                &key.public_key
                    .as_ref()
                    .ok_or_else(|| AdapterError::Validation("Missing public key".to_string()))?,
            )
            .map_err(|e| AdapterError::Validation(format!("Invalid base64 public key: {}", e)))?;

        if private_key_bytes.is_empty() || public_key_bytes.is_empty() {
            return Ok(false);
        }

        let algorithm_lower = key.algorithm.to_lowercase();
        match algorithm_lower.as_str() {
            "x25519" | "curve25519box" => {
                self.validate_x25519_keypair(&private_key_bytes, &public_key_bytes)
            }
            "ed25519" => self.validate_ed25519_keypair(&private_key_bytes, &public_key_bytes),
            _ => Err(AdapterError::Validation(format!(
                "Unsupported algorithm for validation: {}",
                key.algorithm
            ))),
        }
    }
}
