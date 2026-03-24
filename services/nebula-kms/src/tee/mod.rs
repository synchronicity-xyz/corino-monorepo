//! TEE contract utilities
//!
//! This module provides utilities for interacting with the TeeManagement smart contract
//! on Sepolia testnet.
//!
//! # Features
//!
//! This module requires the `tee-contract` feature flag:
//!
//! ```toml
//! [dependencies]
//! nebula-kms = { version = "1.0", features = ["tee-contract"] }
//! ```
//!
//! # Example
//!
//! ```no_run
//! use nebula_kms::tee::{is_tee_active, TEE_MANAGEMENT_CONTRACT};
//!
//! # tokio_test::block_on(async {
//! let is_active = is_tee_active(
//!     TEE_MANAGEMENT_CONTRACT,
//!     "0x314cf158231c079Bfc5eC64CaD814fe43F4dCaa9",
//!     None,
//! ).await.unwrap();
//!
//! println!("TEE is active: {}", is_active);
//! # });
//! ```

pub mod constants;
pub mod contract;

pub use constants::*;
pub use contract::*;
