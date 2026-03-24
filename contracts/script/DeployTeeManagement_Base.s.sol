// SPDX-License-Identifier: MIT
pragma solidity ^0.8.22;

import "forge-std/Script.sol";
import "../src/TeeManagement.sol";
import "@openzeppelin/contracts/proxy/ERC1967/ERC1967Proxy.sol";

contract DeployTeeManagement_Base is Script {
    function run() external {
        uint256 deployerPrivateKey = vm.envUint("PRIVATE_KEY");
        
        vm.startBroadcast(deployerPrivateKey);
        
        // Deploy implementation contract
        TeeManagement implementation = new TeeManagement();

        // Deploy proxy pointing to implementation and call initialize()
        ERC1967Proxy proxy = new ERC1967Proxy(
            address(implementation),
            abi.encodeCall(TeeManagement.initialize, ())
        );

        // Cast proxy address to TeeManagement for convenience
        TeeManagement teeManagement = TeeManagement(address(proxy));
        
        console.log("=================================================");
        console.log("TeeManagement deployed to Base (UUPS Upgradeable)!");
        console.log("=================================================");
        console.log("Network: Base");
        console.log("Implementation Address:", address(implementation));
        console.log("Proxy Address:", address(teeManagement));
        console.log("Owner:", msg.sender);
        console.log("=================================================");
        console.log("");
        console.log("Next steps:");
        console.log("1. Set DCAP verifier: setVerifier(address)");
        console.log("2. Configure stake amounts per role: setStake(Role, amount)");
        console.log("3. Register code hashes: addHash(bytes, Role)");
        console.log("4. Set code hash status to Active in codeHashList");
        console.log("5. Set thresholds if needed (default is 1 for each)");
        console.log("6. Link to DstackApp: cast send DSTACK_APP_ADDRESS");
        console.log("   \"setTeeManagementContract(address)\"", address(teeManagement));
        
        vm.stopBroadcast();
    }
}
