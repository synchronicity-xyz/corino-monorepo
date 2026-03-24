//! Tests for Sepolia testnet contract integration

use crate::common::{setup_sepolia_test_env, setup_test_tracing};
use lit_rust_sdk::{
    types::{LitAbility, LitResourceAbilityRequest, LitResourceAbilityRequestResource},
    LitNetwork, LitNodeClient, LitNodeClientConfig,
};
use std::time::Duration;

#[tokio::test]
async fn test_sepolia_contract_configuration() {
    setup_test_tracing();
    setup_sepolia_test_env();

    // Verify environment variables are set correctly
    let contract_address = std::env::var("ACCESS_CONTROL_CONTRACT_ADDRESS")
        .expect("ACCESS_CONTROL_CONTRACT_ADDRESS should be set");
    let function_name = std::env::var("ACCESS_CONTROL_FUNCTION_NAME")
        .expect("ACCESS_CONTROL_FUNCTION_NAME should be set");
    let expected_value = std::env::var("ACCESS_CONTROL_EXPECTED_VALUE")
        .expect("ACCESS_CONTROL_EXPECTED_VALUE should be set");

    tracing::info!("Contract address: {}", contract_address);
    tracing::info!("Function name: {}", function_name);
    tracing::info!("Expected value: {}", expected_value);

    // Validate contract address format
    assert!(
        contract_address.starts_with("0x"),
        "Contract address should start with 0x"
    );
    assert_eq!(
        contract_address.len(),
        42,
        "Contract address should be 42 characters long"
    );

    // Validate function name
    assert_eq!(function_name, "isUserWhitelisted");

    // Validate expected value
    assert_eq!(expected_value, "true");
}

#[tokio::test]
async fn test_lit_protocol_connection() {
    setup_test_tracing();
    setup_sepolia_test_env();

    // Test connection to Lit Protocol DatilDev network
    let config = LitNodeClientConfig {
        lit_network: LitNetwork::DatilDev,
        alert_when_unauthorized: true,
        debug: true,
        connect_timeout: Duration::from_secs(30),
        check_node_attestation: false,
    };

    let mut client = LitNodeClient::new(config)
        .await
        .expect("Failed to create Lit client");

    tracing::info!("Created Lit Protocol client");

    // Attempt to connect to the network
    let connection_result = client.connect().await;

    match connection_result {
        Ok(()) => {
            tracing::info!("Successfully connected to Lit Protocol network");
            let connected_nodes = client.connected_nodes();
            tracing::info!("Connected to {} nodes", connected_nodes.len());
            assert!(
                !connected_nodes.is_empty(),
                "Should be connected to at least one node"
            );
        }
        Err(e) => {
            tracing::warn!("Failed to connect to Lit Protocol: {}", e);
            // Don't fail the test if network is unavailable
            // This allows tests to run in environments without network access
        }
    }
}

#[tokio::test]
async fn test_access_control_conditions_format() {
    setup_test_tracing();
    setup_sepolia_test_env();

    let contract_address = std::env::var("ACCESS_CONTROL_CONTRACT_ADDRESS").unwrap();
    let function_name = std::env::var("ACCESS_CONTROL_FUNCTION_NAME").unwrap();
    let expected_value = std::env::var("ACCESS_CONTROL_EXPECTED_VALUE").unwrap();

    // Test that we can create access control conditions in the expected format
    let access_control_condition = serde_json::json!({
        "conditionType": "evmContract",
        "contractAddress": contract_address,
        "functionName": function_name,
        "functionParams": [":userAddress"],
        "functionAbi": {
            "inputs": [{"name": "user", "type": "address"}],
            "name": function_name,
            "outputs": [{"name": "", "type": "bool"}],
            "stateMutability": "view",
            "type": "function"
        },
        "chain": "baseSepolia",
        "returnValueTest": {
            "comparator": "=",
            "value": expected_value == "true"
        }
    });

    tracing::info!(
        "Access control condition: {}",
        serde_json::to_string_pretty(&access_control_condition).unwrap()
    );

    // Validate the condition structure
    assert!(access_control_condition["conditionType"].is_string());
    assert!(access_control_condition["contractAddress"].is_string());
    assert!(access_control_condition["functionName"].is_string());
    assert!(access_control_condition["functionParams"].is_array());
    assert!(access_control_condition["functionAbi"].is_object());
    assert!(access_control_condition["chain"].is_string());
    assert!(access_control_condition["returnValueTest"].is_object());
}

#[tokio::test]
async fn test_resource_ability_requests() {
    setup_test_tracing();
    setup_sepolia_test_env();

    // Test creating resource ability requests for key encryption
    let resource_ability_requests = vec![LitResourceAbilityRequest {
        resource: LitResourceAbilityRequestResource {
            resource: "*".to_string(),
            resource_prefix: "lit-accesscontrolcondition".to_string(),
        },
        ability: LitAbility::AccessControlConditionDecryption.to_string(),
    }];

    tracing::info!("Resource ability requests: {:?}", resource_ability_requests);

    assert_eq!(resource_ability_requests.len(), 1);
    assert_eq!(resource_ability_requests[0].resource.resource, "*");
    assert_eq!(
        resource_ability_requests[0].resource.resource_prefix,
        "lit-accesscontrolcondition"
    );
}

#[tokio::test]
async fn test_sepolia_chain_configuration() {
    setup_test_tracing();
    setup_sepolia_test_env();

    let chain = std::env::var("CHAIN").unwrap();
    let lit_chain = std::env::var("LIT_CHAIN").unwrap();

    tracing::info!("Chain: {}", chain);
    tracing::info!("Lit Chain: {}", lit_chain);

    // Verify chain configuration is correct for Sepolia
    assert_eq!(chain, "baseSepolia");
    assert_eq!(lit_chain, "baseSepolia");

    // Test that chain is valid for Lit Protocol
    let valid_chains = [
        "ethereum",
        "sepolia",
        "base",
        "baseSepolia",
        "polygon",
        "mumbai",
        "bsc",
        "bscTestnet",
        "avalanche",
        "fuji",
    ];

    assert!(
        valid_chains.contains(&chain.as_str()),
        "Chain '{}' should be valid for Lit Protocol",
        chain
    );
}
