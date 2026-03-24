// SPDX-License-Identifier: MIT
pragma solidity ^0.8.22;

import "forge-std/Script.sol";
import "forge-std/console2.sol";

interface IDstackApp {
    function addComposeHash(bytes32 composeHash) external;

    function allowedComposeHashes(
        bytes32 composeHash
    ) external view returns (bool);

    function owner() external view returns (address);
}

contract AddComposeHashScript is Script {
    // Base mainnet contract address you provided
    address constant APP = 0xb5D61aFDFeD750217231FEE9c3cEdDA33eA2db3d;

    // Compose hash to add
    bytes32 constant COMPOSE_HASH =
        0x3ca5b1017da9ccb420e328eb97c45f537de9882acd0784bc16ed7296dbd1b076;
    bytes32 constant COMPOSE_HASH2 =
        0x679d4e8f1db8554fdec3382b2e74d0c24b7bc6af1113cffe6e516e037dfa518b;

    function run() external {
        uint256 pk = vm.envUint("PRIVATE_KEY");
        bytes32 composeHash = COMPOSE_HASH2;

        address sender = vm.addr(pk);

        console2.log("App:", APP);
        console2.log("Sender:", sender);

        // Safety: ensure we're calling from the owner
        address currentOwner = IDstackApp(APP).owner();
        console2.log("Owner:", currentOwner);
        require(sender == currentOwner, "PRIVATE_KEY is not the owner");

        // Check state before
        bool beforeAllowed = IDstackApp(APP).allowedComposeHashes(composeHash);
        console2.log("Allowed before:", beforeAllowed);

        // Send tx
        vm.startBroadcast(pk);
        IDstackApp(APP).addComposeHash(composeHash);
        vm.stopBroadcast();

        // Check state after
        bool afterAllowed = IDstackApp(APP).allowedComposeHashes(composeHash);
        console2.log("Allowed after:", afterAllowed);
        require(afterAllowed, "Compose hash was not added");
    }
}
