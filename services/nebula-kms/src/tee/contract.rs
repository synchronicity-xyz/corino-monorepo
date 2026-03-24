//! TeeManagement contract interaction functions
//!
//! This module provides functions to interact with the TeeManagement smart contract
//! deployed on Sepolia testnet.
//!
//! # Features
//! - Check if a wallet is registered as an active TEE
//! - Activate/deactivate TEEs (requires appropriate privileges)

use alloy::{
    network::EthereumWallet, primitives::Address, providers::ProviderBuilder,
    signers::local::PrivateKeySigner,
};
use anyhow::{anyhow, Result};
use std::str::FromStr;

use super::constants::{TeeManagement, DEFAULT_SEPOLIA_RPC};

/// Check if a wallet address is registered as an active TEE
///
/// This calls the `isTeeActive(address)` view function on the TeeManagement contract.
/// This is a read-only operation that does not require gas or a wallet.
///
/// # Arguments
/// * `contract_address` - TeeManagement contract address (use TEE_MANAGEMENT_CONTRACT constant)
/// * `wallet_address` - Wallet address to check
/// * `rpc_url` - Optional Sepolia RPC URL (uses default public RPC if None)
///
/// # Returns
/// * `Ok(true)` if wallet is registered and active
/// * `Ok(false)` if wallet is not registered or inactive
/// * `Err(_)` if RPC call fails
///
/// # Example
/// ```no_run
/// use nebula_kms::tee::{is_tee_active, TEE_MANAGEMENT_CONTRACT};
///
/// # tokio_test::block_on(async {
/// let is_active = is_tee_active(
///     TEE_MANAGEMENT_CONTRACT,
///     "0x314cf158231c079Bfc5eC64CaD814fe43F4dCaa9",
///     None,
/// ).await.unwrap();
/// # });
/// ```
pub async fn is_tee_active(
    contract_address: &str,
    wallet_address: &str,
    rpc_url: Option<&str>,
) -> Result<bool> {
    let rpc = rpc_url.unwrap_or(DEFAULT_SEPOLIA_RPC);

    // Parse addresses
    let contract_addr = Address::from_str(contract_address)
        .map_err(|e| anyhow!("Invalid contract address: {}", e))?;
    let wallet_addr =
        Address::from_str(wallet_address).map_err(|e| anyhow!("Invalid wallet address: {}", e))?;

    // Create provider (read-only, no wallet needed)
    let provider = ProviderBuilder::new()
        .connect_http(rpc.parse().map_err(|e| anyhow!("Invalid RPC URL: {}", e))?);

    // Create contract instance
    let contract = TeeManagement::new(contract_addr, provider);

    // Call isTeeActive function
    let is_active = contract
        .isTeeActive(wallet_addr)
        .call()
        .await
        .map_err(|e| anyhow!("Failed to call isTeeActive: {}", e))?;

    tracing::info!(
        "Wallet {} is {} on TeeManagement contract",
        wallet_address,
        if is_active { "ACTIVE" } else { "INACTIVE" }
    );

    Ok(is_active)
}

/// Activate a TEE wallet on the TeeManagement contract
///
/// This calls the `activateTee(address)` function. Requires contract owner privileges.
/// The wallet must already be registered via `onboardTEE()`.
///
/// # Arguments
/// * `contract_address` - TeeManagement contract address
/// * `wallet_address` - Wallet address to activate
/// * `owner_private_key` - Private key of contract owner (no 0x prefix)
/// * `rpc_url` - Optional Sepolia RPC URL
///
/// # Returns
/// * `Ok(())` if activation transaction succeeded
/// * `Err(_)` if transaction fails or wallet not registered
///
/// # Example
/// ```no_run
/// use nebula_kms::tee::{activate_tee, TEE_MANAGEMENT_CONTRACT};
///
/// # tokio_test::block_on(async {
/// activate_tee(
///     TEE_MANAGEMENT_CONTRACT,
///     "0x314cf158231c079Bfc5eC64CaD814fe43F4dCaa9",
///     "your_owner_private_key_here",
///     None,
/// ).await.unwrap();
/// # });
/// ```
pub async fn activate_tee(
    contract_address: &str,
    wallet_address: &str,
    owner_private_key: &str,
    rpc_url: Option<&str>,
) -> Result<()> {
    let rpc = rpc_url.unwrap_or(DEFAULT_SEPOLIA_RPC);

    // Parse addresses
    let contract_addr = Address::from_str(contract_address)
        .map_err(|e| anyhow!("Invalid contract address: {}", e))?;
    let wallet_addr =
        Address::from_str(wallet_address).map_err(|e| anyhow!("Invalid wallet address: {}", e))?;

    // Create signer from private key
    let private_key = owner_private_key.trim_start_matches("0x");
    let signer = PrivateKeySigner::from_str(private_key)
        .map_err(|e| anyhow!("Invalid private key: {}", e))?;

    let wallet = EthereumWallet::from(signer);

    // Create provider with wallet
    let provider = ProviderBuilder::new()
        .wallet(wallet)
        .connect_http(rpc.parse().map_err(|e| anyhow!("Invalid RPC URL: {}", e))?);

    // Create contract instance
    let contract = TeeManagement::new(contract_addr, provider);

    tracing::info!("Activating TEE wallet: {}", wallet_address);

    // Call activateTee function
    let tx_builder = contract.activateTee(wallet_addr);
    let pending_tx = tx_builder
        .send()
        .await
        .map_err(|e| anyhow!("Failed to send activateTee transaction: {}", e))?;

    tracing::info!("Waiting for transaction confirmation...");

    let receipt = pending_tx
        .get_receipt()
        .await
        .map_err(|e| anyhow!("Failed to get transaction receipt: {}", e))?;

    if receipt.status() {
        tracing::info!("✓ TEE wallet {} activated successfully", wallet_address);
        Ok(())
    } else {
        Err(anyhow!("Transaction failed: TEE activation reverted"))
    }
}

/// Deactivate a TEE wallet on the TeeManagement contract
///
/// This calls the `deactivateTee(address)` function. Can be called by:
/// - Contract owner
/// - The TEE wallet itself
/// - The TEE's delegate wallet
///
/// # Arguments
/// * `contract_address` - TeeManagement contract address
/// * `wallet_address` - Wallet address to deactivate
/// * `caller_private_key` - Private key of authorized caller (owner/TEE/delegate)
/// * `rpc_url` - Optional Sepolia RPC URL
///
/// # Returns
/// * `Ok(())` if deactivation transaction succeeded
/// * `Err(_)` if transaction fails or caller not authorized
///
/// # Example
/// ```no_run
/// use nebula_kms::tee::{deactivate_tee, TEE_MANAGEMENT_CONTRACT};
///
/// # tokio_test::block_on(async {
/// deactivate_tee(
///     TEE_MANAGEMENT_CONTRACT,
///     "0x314cf158231c079Bfc5eC64CaD814fe43F4dCaa9",
///     "your_private_key_here",
///     None,
/// ).await.unwrap();
/// # });
/// ```
pub async fn deactivate_tee(
    contract_address: &str,
    wallet_address: &str,
    caller_private_key: &str,
    rpc_url: Option<&str>,
) -> Result<()> {
    let rpc = rpc_url.unwrap_or(DEFAULT_SEPOLIA_RPC);

    // Parse addresses
    let contract_addr = Address::from_str(contract_address)
        .map_err(|e| anyhow!("Invalid contract address: {}", e))?;
    let wallet_addr =
        Address::from_str(wallet_address).map_err(|e| anyhow!("Invalid wallet address: {}", e))?;

    // Create signer from private key
    let private_key = caller_private_key.trim_start_matches("0x");
    let signer = PrivateKeySigner::from_str(private_key)
        .map_err(|e| anyhow!("Invalid private key: {}", e))?;

    let wallet = EthereumWallet::from(signer);

    // Create provider with wallet
    let provider = ProviderBuilder::new()
        .wallet(wallet)
        .connect_http(rpc.parse().map_err(|e| anyhow!("Invalid RPC URL: {}", e))?);

    // Create contract instance
    let contract = TeeManagement::new(contract_addr, provider);

    tracing::info!("Deactivating TEE wallet: {}", wallet_address);

    // Call deactivateTee function
    let tx_builder = contract.deactivateTee(wallet_addr);
    let pending_tx = tx_builder
        .send()
        .await
        .map_err(|e| anyhow!("Failed to send deactivateTee transaction: {}", e))?;

    tracing::info!("Waiting for transaction confirmation...");

    let receipt = pending_tx
        .get_receipt()
        .await
        .map_err(|e| anyhow!("Failed to get transaction receipt: {}", e))?;

    if receipt.status() {
        tracing::info!("✓ TEE wallet {} deactivated successfully", wallet_address);
        Ok(())
    } else {
        Err(anyhow!("Transaction failed: TEE deactivation reverted"))
    }
}
