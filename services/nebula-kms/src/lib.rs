//! # Nebula KMS Shared Library
//!
//! This crate provides shared types, utilities, and error handling for the Nebula KMS system.
//! It contains common functionality used across key-generation and key-retrieval services.
//!
//! ## Feature Flags
//!
//! - `lit-protocol`: Enables Lit Protocol utilities (IPFS hashing, access control conditions)
//! - `tee-contract`: Enables TEE contract interaction (requires Alloy)
//! - `testing`: Enables testing utilities and helpers

pub mod config;
pub mod errors;
pub mod http;
pub mod types;

// Lit Protocol utilities (requires "lit-protocol" feature)
#[cfg(feature = "lit-protocol")]
pub mod lit;

// TEE contract utilities (requires "tee-contract" feature)
#[cfg(feature = "tee-contract")]
pub mod tee;

// Testing utilities - available for all tests in the crate and dependent crates
#[cfg(any(test, feature = "testing"))]
pub mod testing;

// Re-export commonly used items
pub use config::*;
pub use errors::{NebulaError, NebulaResult};
pub use http::*;
pub use types::*;

// Convenience prelude for common imports
pub mod prelude {
    pub use crate::errors::{NebulaError, NebulaResult};
    pub use crate::types::*;

    #[cfg(feature = "lit-protocol")]
    pub use crate::lit::{compute_ipfs_hash, create_action_identity_condition};

    #[cfg(feature = "tee-contract")]
    pub use crate::tee::{is_tee_active, TEE_MANAGEMENT_CONTRACT};
}
