use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use sov_api_spec::Client as SovClient;
use tracing::{info, warn};

// Import Lit Protocol types for creating access control conditions
// Removed unused imports - now using access control conditions from parameter

// Import the proper types for transaction creation and signing
use neb_key_management::{CallMessage, KeyType};
use rollup_starter::rollup::StarterRollup;
use sov_address::EvmCryptoSpec;
use sov_modules_api::{
    capabilities::UniquenessData,
    transaction::{PriorityFeeBips, Transaction, UnsignedTransaction},
    Amount, CryptoSpec, SafeString,
};
use sov_modules_rollup_blueprint::RollupBlueprint;
use sov_modules_stf_blueprint::Runtime as RuntimeTrait;
use sov_rollup_interface::execution_mode::Native;
use stf_starter::RuntimeCall;

// Type aliases following the soak test pattern
type Runtime = <StarterRollup<Native> as RollupBlueprint<Native>>::Runtime;
type Spec = <StarterRollup<Native> as RollupBlueprint<Native>>::Spec;

// Chain ID constant - should match your rollup's chain ID
const CHAIN_ID: u64 = 4321;

/// Client for sending transactions to the Nebula rollup
#[derive(Clone)]
pub struct RollupClient {
    sov_client: SovClient,
    private_key: String,
    nonce: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl RollupClient {
    /// Create a new rollup client using Sovereign SDK
    pub fn new(rollup_url: String, private_key: String) -> Self {
        tracing::debug!("Creating Sovereign SDK client for URL: {}", rollup_url);
        let sov_client = SovClient::new(&rollup_url);

        Self {
            sov_client,
            private_key,
            nonce: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
        }
    }

    /// Send a key generation transaction to the Sovereign rollup using the SDK client
    pub async fn send_key_generation_transaction(
        &self,
        key_type: &str,
        key_hash: &str,
        ciphertext: &str,
        access_control_conditions: &str,
    ) -> Result<Value> {
        tracing::debug!("Sending key generation transaction: key_type={}", key_type);

        info!("🚀 Creating and signing transaction for rollup...");

        // Convert key_type to enum
        let key_type_enum = match key_type {
            "aes256" | "aes" => KeyType::AES,
            "asymmetric" => KeyType::Asymmetric,
            _ => return Err(anyhow!("Invalid key type: {}", key_type)),
        };

        // Convert base64 ciphertext to bytes
        use base64::Engine;
        let ciphertext_bytes = base64::engine::general_purpose::STANDARD
            .decode(ciphertext)
            .map_err(|e| anyhow!("Failed to decode base64 ciphertext: {}", e))?;

        // Use the access control conditions passed from the Lit Protocol adapter
        // These should already be properly formatted JSON from the encryption process
        tracing::debug!(
            "Using access control conditions: {}",
            access_control_conditions
        );

        let access_control_bytes = access_control_conditions.as_bytes().to_vec();

        // Debug logging for rollup submission
        tracing::debug!(
            "Rollup submission: key_hash={}, key_type={:?}, ciphertext_len={}, access_control_len={}",
            key_hash, key_type_enum, ciphertext_bytes.len(), access_control_bytes.len()
        );

        // Create SafeString for key_hash
        let safe_key_hash = SafeString::try_from(key_hash.to_string())
            .map_err(|e| anyhow!("Invalid key_hash: {:?}", e))?;

        // Create the runtime call
        let msg = RuntimeCall::NebulaKeyManagement(CallMessage::KeyGeneration {
            key_type: key_type_enum,
            ciphertext: ciphertext_bytes,
            key_hash: safe_key_hash,
            access_control_conditions: access_control_bytes,
        });

        tracing::debug!("Created RuntimeCall for submission to rollup");

        // Convert private key string to proper type using JSON deserialization
        let hex_str = self.private_key.trim_start_matches("0x");

        // Validate that hex_str contains only valid hex characters
        if !hex_str.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(anyhow!(
                "Private key contains invalid hex characters: {}",
                hex_str
            ));
        }

        // Validate hex string length (64 characters for 32 bytes)
        if hex_str.len() != 64 {
            return Err(anyhow!(
                "Private key must be 64 hex characters (32 bytes), got {} characters",
                hex_str.len()
            ));
        }

        tracing::debug!("Parsing private key hex: length={}", hex_str.len());

        let private_key: <EvmCryptoSpec as CryptoSpec>::PrivateKey =
            serde_json::from_str(&format!("\"{}\"", hex_str))
                .map_err(|e| anyhow!("Failed to parse private key '{}': {}", hex_str, e))?;

        // Create unsigned transaction
        let nonce = self.nonce.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let unsigned_tx = UnsignedTransaction::new(
            msg,
            CHAIN_ID,
            PriorityFeeBips::ZERO,
            Amount::new(100_000_000), // Max gas
            UniquenessData::Generation(nonce),
            None, // No memo
        );

        // Sign the transaction
        let signed_tx = Transaction::<Runtime, Spec>::new_signed_tx(
            &private_key,
            &<Runtime as RuntimeTrait<Spec>>::CHAIN_HASH,
            unsigned_tx,
        );

        tracing::debug!("Transaction signed successfully");

        // Send the signed transaction
        match self.sov_client.send_txs_to_sequencer(&[signed_tx]).await {
            Ok(response) => {
                info!("✅ Successfully sent transaction to rollup via Sovereign SDK");
                tracing::debug!("SDK Response: {:?}", response);

                Ok(json!({
                    "status": "success",
                    "response": "Transaction sent successfully",
                    "tx_data": {
                        "key_type": key_type,
                        "key_hash": key_hash
                    }
                }))
            }
            Err(e) => {
                warn!("❌ Failed to send transaction via Sovereign SDK: {}", e);
                Err(anyhow!("Sovereign SDK transaction failed: {}", e))
            }
        }
    }

    /// Compute Ethereum address from private key
    /// This is a simplified version - in production you'd want proper key derivation
    #[allow(dead_code)]
    fn compute_address_from_private_key(&self) -> String {
        // For now, return a placeholder address
        // In a real implementation, you'd derive the address from the private key
        "0x742d35Cc6634C0532925a3b8D6Ac6d6C5b9e4f5e".to_string()
    }
}
