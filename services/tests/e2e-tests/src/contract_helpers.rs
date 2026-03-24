//! Test-specific contract utilities for E2E tests
//!
//! This module contains test-only helper functions. Production-ready contract
//! utilities have been moved to `nebula_kms::tee` and `nebula_kms::lit` modules.

use serde_json::json;

// Re-export production utilities from nebula-kms
pub use nebula_kms::tee::{
    activate_tee, deactivate_tee, get_tee_management_abi, is_tee_active, DEFAULT_SEPOLIA_RPC,
    TEE_MANAGEMENT_CONTRACT,
};

pub use nebula_kms::lit::create_tee_access_control_condition;

// ============================================================================
// Test-Only Helper Functions
// ============================================================================

/// Generate a mock TEE address for testing
///
/// This is a placeholder address used in tests that don't require actual
/// contract interaction.
pub fn generate_mock_tee_address() -> String {
    // In real tests, this would be a valid TEE address registered on the contract
    "0x1234567890123456789012345678901234567890".to_string()
}

/// Generate an invalid address for negative testing
///
/// Used to test error handling when invalid addresses are provided
pub fn generate_invalid_address() -> String {
    "0x0000000000000000000000000000000000000000".to_string()
}

/// Create mock authentication context for key retrieval testing
///
/// This creates a fake authentication context for tests that need to simulate
/// authenticated requests without performing real signature verification.
pub fn create_mock_auth_context() -> serde_json::Value {
    json!({
        "signature": "0x...", // In real tests, this would be a valid signature
        "message": "Auth message for key retrieval",
        "timestamp": chrono::Utc::now().timestamp()
    })
}
