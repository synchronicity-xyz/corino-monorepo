//! Lit Action utilities for loading, validating, and hashing JavaScript code
//!
//! This module provides utilities for:
//! - Computing IPFS hashes for Lit Action code identity verification
//! - Creating access control conditions based on Lit Action identity
//! - Validating Lit Action code structure
//! - Loading Lit Action files from the filesystem

use anyhow::{Context, Result};
use lit_rust_sdk::types::{
    ReturnValueTest, UnifiedAccessControlCondition, UnifiedAccessControlConditionItem,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

/// Compute IPFS hash (CID v0) of Lit Action code for identity verification
///
/// This creates a deterministic identifier for the Lit Action code that can be
/// used in access control conditions to ensure only specific code can decrypt.
///
/// # Arguments
/// * `code` - The JavaScript code to hash
///
/// # Returns
/// IPFS CID as a base58-encoded string starting with "Qm"
///
/// # Example
/// ```
/// use nebula_kms::lit::compute_ipfs_hash;
///
/// let code = "console.log('hello')";
/// let hash = compute_ipfs_hash(code).unwrap();
/// assert!(hash.starts_with("Qm"));
/// ```
pub fn compute_ipfs_hash(code: &str) -> Result<String> {
    use cid::Cid;
    use multihash::Multihash;

    // Hash the code with SHA-256
    let mut hasher = Sha256::new();
    hasher.update(code.as_bytes());
    let hash_bytes = hasher.finalize();

    // Create multihash for SHA-256 (code 0x12, size 32)
    let mh = Multihash::wrap(0x12, &hash_bytes).context("Failed to create multihash")?;

    // Create CID v0 (base58btc encoding)
    let cid = Cid::new_v0(mh).context("Failed to create CID")?;

    // Encode as base58 string (Qm...)
    Ok(cid.to_string())
}

/// Create an access control condition that requires a specific Lit Action
///
/// This creates a condition that checks if the currently executing Lit Action
/// has a specific IPFS hash, ensuring only approved code can decrypt.
///
/// # Arguments
/// * `ipfs_hash` - The expected IPFS CID of the Lit Action (starts with "Qm")
///
/// # Returns
/// A UnifiedAccessControlCondition for code identity verification
///
/// # Example
/// ```
/// use nebula_kms::lit::create_action_identity_condition;
///
/// let condition = create_action_identity_condition("QmX123...".to_string());
/// ```
pub fn create_action_identity_condition(ipfs_hash: String) -> UnifiedAccessControlCondition {
    UnifiedAccessControlCondition::AccessControl(UnifiedAccessControlConditionItem {
        condition_type: "accessControl".to_string(),
        contract_address: "".to_string(),
        standard_contract_type: "".to_string(),
        chain: "ethereum".to_string(),
        method: "".to_string(),
        parameters: vec![":currentActionIpfsId".to_string()],
        return_value_test: ReturnValueTest {
            comparator: "=".to_string(),
            value: ipfs_hash,
        },
    })
}

/// Validate that Lit Action code looks reasonable
///
/// Performs basic sanity checks on Lit Action code before execution
///
/// # Arguments
/// * `code` - The JavaScript code to validate
///
/// # Returns
/// * `Ok(())` if code passes basic validation
/// * `Err(_)` if code is empty, too large, or appears invalid
pub fn validate_lit_action_code(code: &str) -> Result<()> {
    if code.trim().is_empty() {
        anyhow::bail!("Lit Action code is empty");
    }

    if code.len() > 1_000_000 {
        anyhow::bail!("Lit Action code is too large (>1MB)");
    }

    // Check for basic JavaScript validity markers
    if !code.contains("Lit.Actions") && !code.contains("console.log") {
        tracing::warn!("Lit Action code doesn't appear to use Lit Actions API");
    }

    Ok(())
}

/// Load Lit Action JavaScript code from a file
///
/// # Arguments
/// * `path` - Absolute or relative path to the JavaScript file
///
/// # Returns
/// The JavaScript code as a String
///
/// # Example
/// ```no_run
/// use nebula_kms::lit::load_lit_action_from_path;
///
/// let code = load_lit_action_from_path("lit-actions/tee_attestation_bundled.js").unwrap();
/// ```
pub fn load_lit_action_from_path<P: AsRef<Path>>(path: P) -> Result<String> {
    let path = path.as_ref();

    tracing::debug!("Loading Lit Action from: {:?}", path);

    fs::read_to_string(path).with_context(|| format!("Failed to read Lit Action from {:?}", path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ipfs_hash_format() {
        let code = "console.log('test')";
        let hash = compute_ipfs_hash(code).unwrap();

        // IPFS CID v0 always starts with "Qm"
        assert!(hash.starts_with("Qm"));
        assert!(hash.len() > 40); // Typical CID length
    }

    #[test]
    fn test_ipfs_hash_deterministic() {
        let code = "const x = 1;";
        let hash1 = compute_ipfs_hash(code).unwrap();
        let hash2 = compute_ipfs_hash(code).unwrap();

        // Same code should produce same hash
        assert_eq!(hash1, hash2);
    }

    #[test]
    fn test_ipfs_hash_different_code() {
        let code1 = "const x = 1;";
        let code2 = "const x = 2;";
        let hash1 = compute_ipfs_hash(code1).unwrap();
        let hash2 = compute_ipfs_hash(code2).unwrap();

        // Different code should produce different hashes
        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_create_action_identity_condition() {
        let hash = "QmTestHash123".to_string();
        let condition = create_action_identity_condition(hash.clone());

        match condition {
            UnifiedAccessControlCondition::AccessControl(item) => {
                assert_eq!(item.condition_type, "accessControl");
                assert_eq!(item.parameters, vec![":currentActionIpfsId"]);
                assert_eq!(item.return_value_test.comparator, "=");
                assert_eq!(item.return_value_test.value, hash);
            }
            _ => panic!("Expected AccessControl condition"),
        }
    }

    #[test]
    fn test_validate_empty_code() {
        let result = validate_lit_action_code("");
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_valid_code() {
        let code = "Lit.Actions.setResponse({ response: 'test' });";
        let result = validate_lit_action_code(code);
        assert!(result.is_ok());
    }
}
