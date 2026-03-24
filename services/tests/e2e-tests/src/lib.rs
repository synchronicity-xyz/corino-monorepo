//! End-to-end tests for Nebula KMS
//!
//! These tests verify the complete workflow from key generation through
//! encryption, storage, webhook notification, retrieval, and decryption.
//!
//! ## Test Organization
//!
//! All E2E tests are now unified in the `e2e_tests` module, organized into:
//! - **Service Workflow Tests**: Basic service functionality without blockchain
//! - **Contract Integration Tests**: Real Lit Protocol and Sepolia contract integration
//! - **Access Control Scenarios**: Specific access control patterns and edge cases
//!
//! ## Module Structure
//!
//! - `common`: Service management and test setup utilities
//! - `contract_helpers`: Test-specific contract mocks and helpers
//! - `e2e_tests`: Main test suite
//!
//! Production utilities (Lit Actions, TEE contract interaction) are now in `nebula_kms`.

pub mod common;
pub mod contract_helpers;
pub mod e2e_tests;
pub mod encryption_flow;
// Re-export common utilities
pub use common::*;

// Re-export production utilities from nebula_kms for backward compatibility
pub use nebula_kms::lit::{
    compute_ipfs_hash, create_action_identity_condition, load_lit_action_from_path,
    validate_lit_action_code,
};
pub use nebula_kms::tee::{is_tee_active, TEE_MANAGEMENT_CONTRACT};
