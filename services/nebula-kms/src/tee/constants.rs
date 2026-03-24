//! TEE contract constants and configuration
//!
//! This module contains constants for the TeeManagement smart contract
//! including addresses, ABIs, and Alloy contract definitions.

use alloy::sol;
use serde_json::json;

/// TeeManagement contract address on Sepolia testnet
pub const TEE_MANAGEMENT_CONTRACT: &str = "0xfad92cd9af27e200a81102fa64a83c9e57104f3c";

/// Default Sepolia RPC URL
///
/// Using PublicNode as default since rpc.sepolia.org has experienced timeouts
pub const DEFAULT_SEPOLIA_RPC: &str = "https://ethereum-sepolia-rpc.publicnode.com";

// Define the contract ABI using Alloy's sol! macro
sol! {
    #[sol(rpc)]
    contract TeeManagement {
        function isTeeActive(address taddress) view returns (bool);
        function activateTee(address teeAddress);
        function deactivateTee(address deTee);
        function getTeeActive(uint256 id) view returns (bool);
    }
}

/// Get comprehensive TeeManagement contract ABI
///
/// Returns the complete ABI including view functions, state-changing functions,
/// and the onboarding function.
///
/// # Returns
/// JSON Value containing the full contract ABI
pub fn get_tee_management_abi() -> serde_json::Value {
    json!([
        {
            "inputs": [{"name": "taddress", "type": "address"}],
            "name": "isTeeActive",
            "outputs": [{"name": "", "type": "bool"}],
            "stateMutability": "view",
            "type": "function"
        },
        {
            "inputs": [{"name": "id", "type": "uint256"}],
            "name": "getTeeActive",
            "outputs": [{"name": "", "type": "bool"}],
            "stateMutability": "view",
            "type": "function"
        },
        {
            "inputs": [{"name": "id", "type": "uint256"}],
            "name": "getTeeWallet",
            "outputs": [{"name": "", "type": "address"}],
            "stateMutability": "view",
            "type": "function"
        },
        {
            "inputs": [
                {"name": "quote", "type": "bytes"},
                {"name": "role", "type": "uint8"},
                {"name": "teeIpPort", "type": "string"},
                {"name": "delegateWallet", "type": "address"}
            ],
            "name": "onboardTEE",
            "outputs": [{"name": "success", "type": "bool"}],
            "stateMutability": "payable",
            "type": "function"
        },
        {
            "inputs": [{"name": "teeAddress", "type": "address"}],
            "name": "activateTee",
            "outputs": [],
            "stateMutability": "nonpayable",
            "type": "function"
        },
        {
            "inputs": [{"name": "deTee", "type": "address"}],
            "name": "deactivateTee",
            "outputs": [],
            "stateMutability": "nonpayable",
            "type": "function"
        }
    ])
}
