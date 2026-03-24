// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.22;

import "forge-std/Script.sol";
import "../src/DstackKms.sol";
import "../src/DstackApp.sol";
import "@openzeppelin/contracts/proxy/ERC1967/ERC1967Proxy.sol";

contract DeployDstackAppManual_Base is Script {
    // DstackKms contract address on Base
    address constant DSTACK_KMS = 0x2f83172A49584C017F2B256F0FB2Dca14126Ba9C;
    
    // Your deployment parameters
    address constant OWNER = 0xd55959f2A5b1Ea5FEb5dF5D6E2108FbDdD9955Dd;
    bool constant DISABLE_UPGRADES = false;
    bool constant ALLOW_ANY_DEVICE = true;
    bytes32 constant INITIAL_DEVICE_ID = bytes32(0);
    bytes32 constant INITIAL_COMPOSE_HASH = 0x982996dbbfd0b6d15e7f44527a9726e8cea243be9603467bb4ab3d66b78a9ce7;
    
    function run() external {
        uint256 deployerPrivateKey = vm.envUint("PRIVATE_KEY");
        
        vm.startBroadcast(deployerPrivateKey);
        
        // Step 1: Deploy the DstackApp implementation contract (with TeeManagement integration)
        DstackApp implementation = new DstackApp();
        console.log("DstackApp implementation deployed at:", address(implementation));
        
        // Step 2: Prepare initialization data
        bytes memory initData = abi.encodeWithSelector(
            DstackApp.initialize.selector,
            OWNER,
            DISABLE_UPGRADES,
            ALLOW_ANY_DEVICE,
            INITIAL_DEVICE_ID,
            INITIAL_COMPOSE_HASH
        );
        
        // Step 3: Deploy the ERC1967 proxy
        ERC1967Proxy proxy = new ERC1967Proxy(
            address(implementation),
            initData
        );
        address appId = address(proxy);
        console.log("DstackApp proxy (App ID) deployed at:", appId);
        
        // Step 4: Register with DstackKms
        DstackKms kms = DstackKms(DSTACK_KMS);
        kms.registerApp(appId);
        console.log("App registered with DstackKms");
        
        console.log("=================================================");
        console.log("Custom DstackApp deployed to Base!");
        console.log("=================================================");
        console.log("Network: Base");
        console.log("Implementation:", address(implementation));
        console.log("App ID (Proxy):", appId);
        console.log("Owner:", OWNER);
        console.log("Upgrades Disabled:", DISABLE_UPGRADES);
        console.log("Allow Any Device:", ALLOW_ANY_DEVICE);
        console.log("Initial Compose Hash:", vm.toString(INITIAL_COMPOSE_HASH));
        console.log("=================================================");
        console.log("");
        console.log("Next steps:");
        console.log("1. Set TeeManagement contract:");
        console.log("   cast send", appId);
        console.log("   \"setTeeManagementContract(address)\" TEE_MANAGEMENT_ADDRESS");
        console.log("   --private-key $PRIVATE_KEY --rpc-url $BASE_RPC_URL");
        console.log("");
        console.log("2. Verify on Basescan:");
        console.log("   forge verify-contract --chain-id 8453");
        console.log("   ", address(implementation));
        console.log("   src/DstackApp.sol:DstackApp");
        console.log("   --etherscan-api-key YOUR_BASESCAN_API_KEY");
        
        vm.stopBroadcast();
    }
}
