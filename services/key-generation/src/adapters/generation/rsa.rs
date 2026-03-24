use super::super::{AdapterError, BaseAdapter, GeneratedKey, GenerationAdapter};
use async_trait::async_trait;
use base64::{engine::general_purpose, Engine as _};
use chrono::Utc;
use rand::rngs::OsRng;
use rsa::{
    pkcs1::LineEnding,
    pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey},
    traits::PublicKeyParts,
    RsaPrivateKey, RsaPublicKey,
};
use std::collections::HashMap;
use uuid::Uuid;

pub struct RsaAdapter {
    name: String,
    key_size: u32,
    supported_algorithms: Vec<String>,
}

impl RsaAdapter {
    pub fn new(config: &crate::config::Config) -> Result<Self, AdapterError> {
        let key_size = config.generation_keysize.unwrap_or(2048);

        // Validate key size
        if ![1024, 2048, 3072, 4096].contains(&key_size) {
            return Err(AdapterError::Configuration(format!(
                "Invalid RSA key size: {}. Must be 1024, 2048, 3072, or 4096",
                key_size
            )));
        }

        Ok(Self {
            name: "rsa".to_string(),
            key_size,
            supported_algorithms: vec!["rsa".to_string(), "rsa-pss".to_string()],
        })
    }
}

#[async_trait]
impl BaseAdapter for RsaAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    async fn initialize(&mut self) -> Result<(), AdapterError> {
        // Test that we can generate a small RSA key
        let mut rng = OsRng;
        let _test_key = RsaPrivateKey::new(&mut rng, 1024).map_err(|e| {
            AdapterError::Configuration(format!("Failed to generate test RSA key: {}", e))
        })?;
        Ok(())
    }

    async fn health_check(&self) -> Result<(), AdapterError> {
        // Simple health check - try to generate a small RSA key
        let mut rng = OsRng;
        RsaPrivateKey::new(&mut rng, 1024)
            .map_err(|e| AdapterError::HealthCheck(format!("RSA key generation failed: {}", e)))?;
        Ok(())
    }
}

#[async_trait]
impl GenerationAdapter for RsaAdapter {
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

        // Generate RSA key pair
        let mut rng = OsRng;
        let private_key = RsaPrivateKey::new(&mut rng, self.key_size as usize)
            .map_err(|e| AdapterError::Generation(format!("Failed to generate RSA key: {}", e)))?;

        let public_key = RsaPublicKey::from(&private_key);

        // Encode keys to PEM format
        let private_pem = private_key.to_pkcs8_pem(LineEnding::LF).map_err(|e| {
            AdapterError::Generation(format!("Failed to encode private key: {}", e))
        })?;

        let public_pem = public_key
            .to_public_key_pem(LineEnding::LF)
            .map_err(|e| AdapterError::Generation(format!("Failed to encode public key: {}", e)))?;

        let mut metadata = HashMap::new();
        metadata.insert(
            "key_type".to_string(),
            serde_json::Value::String("asymmetric".to_string()),
        );
        metadata.insert(
            "padding_scheme".to_string(),
            serde_json::Value::String(if algorithm == "rsa-pss" {
                "PSS".to_string()
            } else {
                "PKCS1".to_string()
            }),
        );

        Ok(GeneratedKey {
            id: Uuid::new_v4(),
            algorithm: algorithm.to_string(),
            key: general_purpose::STANDARD.encode(private_pem.as_bytes()), // Base64 encode the PEM for storage
            size: Some(self.key_size),
            public_key: Some(public_pem.to_string()),
            private_key: Some(private_pem.to_string()),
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

        // Validate that we have both public and private key components
        if key.public_key.is_none() || key.private_key.is_none() {
            return Ok(false);
        }

        // Try to parse the private key to validate it
        if let Some(private_pem) = &key.private_key {
            match RsaPrivateKey::from_pkcs8_pem(private_pem) {
                Ok(private_key) => {
                    // Validate key size matches
                    let actual_size = private_key.size() * 8; // Convert bytes to bits
                    if let Some(expected_size) = key.size {
                        if actual_size != expected_size as usize {
                            return Ok(false);
                        }
                    }

                    // Validate public key matches private key
                    if let Some(public_pem) = &key.public_key {
                        if let Ok(parsed_public) = RsaPublicKey::from_public_key_pem(public_pem) {
                            let derived_public = RsaPublicKey::from(&private_key);
                            return Ok(parsed_public.n() == derived_public.n()
                                && parsed_public.e() == derived_public.e());
                        }
                    }
                }
                Err(_) => return Ok(false),
            }
        }

        Ok(true)
    }
}
