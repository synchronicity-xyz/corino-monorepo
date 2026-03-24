// SPDX-License-Identifier: MIT
pragma solidity ^0.8.19;

import "forge-std/Test.sol";

contract MrAggregatedTest is Test {
    // Extracted from tmpquote1.txt
    bytes constant MRTD = hex"f06dfda6dce1cf904d4e2bab1dc370634cf95cefa2ceb2de2eee127c9382698090d7a4a13e14c536ec6c9c3c8fa87077";
    bytes constant RTMR0 = hex"68102e7b524af310f7b7d426ce75481e36c40f5d513a9009c046e9d37e31551f0134d954b496a3357fd61d03f07ffe96";
    bytes constant RTMR1 = hex"90c97d4e0438b5cd6d220f0e64a287416215fab8e8d95df9ced2df74fb6e11637a96ebcc5ea0ddd122d5483720cfc478";
    bytes constant RTMR2 = hex"5a68ce140df12f3614931e7880e5aab1e16938d9edf605e009868730e88116fe0563572bd884d3e2fdd07aa3dcc88419";
    bytes constant RTMR3 = hex"37482806f7ba21f994f60d94a0f9409a5d6219b7fde4c514edc821cc5fceaa1648c22af985ec2c8db231275255772d06";
    bytes constant MR_CONFIG_ID = hex"01c43cf7004205b91613492d400ec8336c60bcd094812c9e431bff90cd54470aec000000000000000000000000000000";
    bytes constant MR_OWNER = hex"000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";
    bytes constant MR_OWNER_CONFIG = hex"000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";

    function test_MrAggregated_BackwardCompatible() public pure {
        // Hash without mr_config_id, mr_owner, mr_owner_config (backward compatible)
        bytes32 result = sha256(abi.encodePacked(MRTD, RTMR0, RTMR1, RTMR2, RTMR3));
        
        console.log("MR_AGGREGATED (backward compatible - no mr_config_id/owner/config):");
        console.logBytes32(result);
    }

    function test_MrAggregated_WithAllFields() public pure {
        // Hash with all fields including mr_config_id, mr_owner, mr_owner_config
        bytes32 result = sha256(abi.encodePacked(
            MRTD,
            RTMR0,
            RTMR1,
            RTMR2,
            RTMR3,
            MR_CONFIG_ID,
            MR_OWNER,
            MR_OWNER_CONFIG
        ));
        
        console.log("MR_AGGREGATED (with mr_config_id/owner/config):");
        console.logBytes32(result);
    }

    function test_CompareWithRust() public pure {
        // These are the expected values from Rust - you'll need to fill these in after running the Rust code
        
        bytes32 backwardCompatible = sha256(abi.encodePacked(MRTD, RTMR0, RTMR1, RTMR2, RTMR3));
        bytes32 withAllFields = sha256(abi.encodePacked(
            MRTD,
            RTMR0,
            RTMR1,
            RTMR2,
            RTMR3,
            MR_CONFIG_ID,
            MR_OWNER,
            MR_OWNER_CONFIG
        ));
        
        console.log("\n=== Solidity Results ===");
        console.log("Backward compatible:");
        console.logBytes32(backwardCompatible);
        console.log("\nWith all fields:");
        console.logBytes32(withAllFields);
        
        // After running Rust code, uncomment and add expected values:
        // bytes32 expectedBackwardCompatible = 0x...; // From Rust output
        // bytes32 expectedWithAllFields = 0x...; // From Rust output
        // assertEq(backwardCompatible, expectedBackwardCompatible, "Backward compatible hash mismatch");
        // assertEq(withAllFields, expectedWithAllFields, "Full hash mismatch");
    }
}
