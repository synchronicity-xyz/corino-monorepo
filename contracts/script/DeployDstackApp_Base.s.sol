// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.22;

import "forge-std/Script.sol";
import "../src/DstackKms.sol";
import "../src/DstackApp.sol";

contract DeployDstackApp_Base is Script {
    // DstackKms contract address on Base
    address constant DSTACK_KMS = 0x2f83172A49584C017F2B256F0FB2Dca14126Ba9C;

    // Your deployment parameters
    address constant OWNER = 0x87f727312C99F73864Af4A54C38361c4e3b1DcF7;
    bool constant DISABLE_UPGRADES = false;
    bool constant ALLOW_ANY_DEVICE = true;
    bytes32 constant INITIAL_DEVICE_ID = bytes32(0);
    bytes32 constant INITIAL_COMPOSE_HASH =
        0x982996dbbfd0b6d15e7f44527a9726e8cea243be9603467bb4ab3d66b78a9ce7;

    function run() external {
        uint256 deployerPrivateKey = vm.envUint("PRIVATE_KEY");

        vm.startBroadcast(deployerPrivateKey);

        // Deploy using DstackKms factory (single transaction)
        DstackKms kms = DstackKms(DSTACK_KMS);
        address appId = kms.deployAndRegisterApp(
            OWNER,
            DISABLE_UPGRADES,
            ALLOW_ANY_DEVICE,
            INITIAL_DEVICE_ID,
            INITIAL_COMPOSE_HASH
        );

        console.log("=================================================");
        console.log("DstackApp deployed to Base!");
        console.log("=================================================");
        console.log("Network: Base");
        console.log("DstackKms:", DSTACK_KMS);
        console.log("App ID (DstackApp Proxy):", appId);
        console.log("Owner:", OWNER);
        console.log("Upgrades Disabled:", DISABLE_UPGRADES);
        console.log("Allow Any Device:", ALLOW_ANY_DEVICE);
        console.log("Initial Compose Hash:", vm.toString(INITIAL_COMPOSE_HASH));
        console.log("=================================================");
        console.log("");
        console.log("Next steps:");
        console.log("1. Set TeeManagement contract: cast send", appId);
        console.log(
            '   "setTeeManagementContract(address)" TEE_MANAGEMENT_ADDRESS'
        );
        console.log("2. Update your CVM configuration with App ID:", appId);
        console.log("3. Test KMS authorization flow");

        vm.stopBroadcast();
    }
}
