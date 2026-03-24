// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.22;

import "forge-std/Script.sol";
import "../src/DstackKms.sol";
import "../src/DstackApp.sol";

contract DeployDstackApp is Script {
    // DstackKms contract address on Ethereum mainnet
    address constant DSTACK_KMS = 0xd343a3f5593b93D8056aB5D60c433622d7D65a80;
    
    // Your deployment parameters
    address constant OWNER = 0x2F0441f249BDb0146223a2e3b60c146badd667A4;
    bool constant DISABLE_UPGRADES = false;
    bool constant ALLOW_ANY_DEVICE = true;
    bytes32 constant INITIAL_DEVICE_ID = bytes32(0);  // Zero means no specific device ID
    bytes32 constant INITIAL_COMPOSE_HASH = 0x982996dbbfd0b6d15e7f44527a9726e8cea243be9603467bb4ab3d66b78a9ce7;
    
    function run() external {
        // Get the deployer private key from environment
        uint256 deployerPrivateKey = vm.envUint("PRIVATE_KEY");
        
        // Start broadcasting transactions
        vm.startBroadcast(deployerPrivateKey);
        
        // Option 1: Deploy using DstackKms factory (recommended - single transaction)
        // This will deploy and register the app in one transaction
        DstackKms kms = DstackKms(DSTACK_KMS);
        address appId = kms.deployAndRegisterApp(
            OWNER,
            DISABLE_UPGRADES,
            ALLOW_ANY_DEVICE,
            INITIAL_DEVICE_ID,
            INITIAL_COMPOSE_HASH
        );
        
        console.log("=================================================");
        console.log("DstackApp deployed and registered successfully!");
        console.log("=================================================");
        console.log("App ID (DstackApp Proxy):", appId);
        console.log("Owner:", OWNER);
        console.log("Upgrades Disabled:", DISABLE_UPGRADES);
        console.log("Allow Any Device:", ALLOW_ANY_DEVICE);
        console.log("Initial Compose Hash:", vm.toString(INITIAL_COMPOSE_HASH));
        console.log("=================================================");
        console.log("");
        console.log("Next steps:");
        console.log("1. Update your CVM configuration with App ID:", appId);
        console.log("2. Verify the compose hash is whitelisted");
        console.log("3. Test KMS authorization flow");
        
        vm.stopBroadcast();
    }
}
