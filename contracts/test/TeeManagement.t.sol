// SPDX-License-Identifier: MIT
pragma solidity ^0.8.19;

import "forge-std/Test.sol";
import "../src/TeeManagement.sol";
import "../src/IAutomataDcapAttestationFee.sol";
import "@openzeppelin/contracts/proxy/ERC1967/ERC1967Proxy.sol";
import "forge-std/StdJson.sol";

// Mock DCAP Verifier for testing
contract MockDcapVerifier is IAutomataDcapAttestationFee {
    bool public shouldSucceed = true;

    function verifyAndAttestOnChain(
        bytes calldata
    ) external payable override returns (bool success, bytes memory output) {
        return (shouldSucceed, "");
    }

    function getBp() external pure override returns (uint16) {
        return 0;
    }

    function setShouldSucceed(bool _shouldSucceed) external {
        shouldSucceed = _shouldSucceed;
    }
}

contract TeeManagementTest is Test {
    using stdJson for string;

    TeeManagement public teeManagement;
    MockDcapVerifier public mockVerifier;

    address public owner;
    address public teeOperator1;
    address public teeOperator2;
    address public teeWallet1;
    address public teeWallet2;

    // Hash codes from tmpquote files - MRCONFIG extracted at offset 232
    bytes public hashCodeBase =
        hex"01b498e5faa9e0cfd63cac6862b92f87e14449c8f1b9500474f6f04d5a2c338359000000000000000000000000000000";
    bytes public hashCodeUpgraded =
        hex"01c43cf7004205b91613492d400ec8336c60bcd094812c9e431bff90cd54470aec000000000000000000000000000000";
    bytes public hashCode2 =
        hex"01905c7bb3cc43be8853a0e2d63b9fb8946099ec73593d4ab1cf8b0130058bce39000000000000000000000000000000";

    // Quotes loaded from tmpquote fixtures only
    bytes public quoteBase; // tmpquote2 (base version)
    bytes public quoteUpgraded; // tmpquote1 (upgraded version)
    bytes public quote2; // quote2.txt (different wallet)

    uint256 public constant STAKE_AMOUNT = 1 ether;
    uint256 public constant ATTESTATION_FEE = 0.01 ether;

    function setUp() public {
        owner = address(this);
        teeOperator1 = makeAddr("operator1");
        teeOperator2 = makeAddr("operator2");
        teeWallet1 = address(0x25A0F46417b5b92d2cE5F8C1518102206DEbCCF4); // From tmpquote files
        teeWallet2 = address(0xFa4E851F68C1d74a2E3673eF1Ed870BcdA12FdA1); // From TDXm1Quote

        // Load quotes from tmpquote files only
        string memory root = vm.projectRoot();
        string memory tmpquote1Path = string.concat(
            root,
            "/test/fixtures/tmpquote1.txt"
        );
        string memory tmpquote2Path = string.concat(
            root,
            "/test/fixtures/tmpquote2.txt"
        );
        string memory quote2Path = string.concat(
            root,
            "/test/fixtures/quote2.txt"
        );

        string memory tmpquote1Content = vm.readFile(tmpquote1Path);
        string memory tmpquote2Content = vm.readFile(tmpquote2Path);
        string memory quote2Content = vm.readFile(quote2Path);

        quoteUpgraded = vm.parseJsonBytes(tmpquote1Content, ".quote");
        quoteBase = vm.parseJsonBytes(tmpquote2Content, ".quote");
        quote2 = vm.parseJsonBytes(quote2Content, ".quote");

        // Deploy contracts via proxy
        TeeManagement implementation = new TeeManagement();
        ERC1967Proxy proxy = new ERC1967Proxy(
            address(implementation),
            abi.encodeCall(TeeManagement.initialize, ())
        );
        teeManagement = TeeManagement(address(proxy));
        mockVerifier = new MockDcapVerifier();

        // Fund test addresses
        vm.deal(teeOperator1, 100 ether);
        vm.deal(teeOperator2, 100 ether);
    }

    /* ========== 1. ADD DCAP VERIFIER TESTS ========== */
    // Tests that the owner can successfully set the mockVerifier address (asserting dcapVerifier == mockVerifier) while vm.prank(teeOperator1) expects revert for unauthorized access.

    function test_SetVerifier() public {
        teeManagement.setVerifier(address(mockVerifier));
        assertEq(address(teeManagement.dcapVerifier()), address(mockVerifier));
    }

    function test_SetVerifier_OnlyOwner() public {
        vm.prank(teeOperator1);
        vm.expectRevert();
        teeManagement.setVerifier(address(mockVerifier));
    }

    /* ========== 2. ADD HASH CODES WITH ROLES TESTS ========== */
    // Verifies owner can add 48-byte hash codes (asserting validRoles[hashCode] == FULLNODE and codeHashList[hashCode] == ACTIVE), supports multiple roles with different hashes, rejects non-48-byte hashes, and expects revert when teeOperator1 attempts to add hashes.

    function test_AddHash() public {
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);

        assertEq(
            uint(teeManagement.validRoles(hashCodeBase)),
            uint(TeeManagement.Role.FULLNODE)
        );
        assertEq(
            uint(teeManagement.codeHashList(hashCodeBase)),
            uint(TeeManagement.CodeHashStatus.ACTIVE)
        );
    }

    function test_AddHash_MultipleRoles() public {
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
        teeManagement.addHash(hashCodeUpgraded, TeeManagement.Role.REPLICANODE);

        assertEq(
            uint(teeManagement.validRoles(hashCodeBase)),
            uint(TeeManagement.Role.FULLNODE)
        );
        assertEq(
            uint(teeManagement.validRoles(hashCodeUpgraded)),
            uint(TeeManagement.Role.REPLICANODE)
        );
    }

    function test_AddHash_OnlyOwner() public {
        vm.prank(teeOperator1);
        vm.expectRevert();
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
    }

    function test_AddHash_RevertIfNot48Bytes() public {
        bytes memory shortHash = hex"1234";
        vm.expectRevert("Hash must be 48 bytes");
        teeManagement.addHash(shortHash, TeeManagement.Role.FULLNODE);
    }

    /* ========== 3. SET STAKE FOR A ROLE TESTS ========== */
    // Tests owner can set stake amounts (asserting stakeAmount[FULLNODE] == 1 ether, stakeAmount[REPLICA] == 0.5 ether, stakeAmount[PROVER] == 2 ether) while vm.prank(teeOperator1) expects revert for unauthorized stake modifications.

    function test_SetStake() public {
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);
        assertEq(
            teeManagement.stakeAmount(TeeManagement.Role.FULLNODE),
            STAKE_AMOUNT
        );
    }

    function test_SetStake_MultipleRoles() public {
        teeManagement.setStake(TeeManagement.Role.FULLNODE, 1 ether);
        teeManagement.setStake(TeeManagement.Role.REPLICANODE, 0.5 ether);
        teeManagement.setStake(TeeManagement.Role.PROVER, 2 ether);

        assertEq(
            teeManagement.stakeAmount(TeeManagement.Role.FULLNODE),
            1 ether
        );
        assertEq(
            teeManagement.stakeAmount(TeeManagement.Role.REPLICANODE),
            0.5 ether
        );
        assertEq(teeManagement.stakeAmount(TeeManagement.Role.PROVER), 2 ether);
    }

    function test_SetStake_OnlyOwner() public {
        vm.prank(teeOperator1);
        vm.expectRevert();
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);
    }

    /* ========== 4. SET THRESHOLDS TESTS ========== */
    // Tests teeOperator1 can onboard a TEE with teeWallet1 (0x25A0F46417b5b92d2cE5F8C1518102206DEbCCF4) by sending stake + fee (asserting teeCount == 1, addtocountTee[teeWallet1] == 0, stake == 1 ether, active == false), while rejecting duplicate registrations, inactive hashes, and insufficient funds.

    function test_SetFullNodeThreshold() public {
        teeManagement.setFullNodeThreshold(5);
        (, , uint256 threshold) = teeManagement.nodesTypesStatus(
            TeeManagement.Role.FULLNODE
        );
        assertEq(threshold, 5);
    }

    function test_SetReplicaThreshold() public {
        teeManagement.setReplicaThreshold(3);
        (, , uint256 threshold) = teeManagement.nodesTypesStatus(
            TeeManagement.Role.REPLICANODE
        );
        assertEq(threshold, 3);
    }

    function test_SetProverThreshold() public {
        teeManagement.setProverThreshold(2);
        (, , uint256 threshold) = teeManagement.nodesTypesStatus(
            TeeManagement.Role.PROVER
        );
        assertEq(threshold, 2);
    }

    function test_SetThreshold_RevertIfZero() public {
        vm.expectRevert("Threshold must be greater than 0");
        teeManagement.setFullNodeThreshold(0);
    }

    function test_SetThreshold_OnlyOwner() public {
        vm.prank(teeOperator1);
        vm.expectRevert();
        teeManagement.setFullNodeThreshold(5);
    }

    /* ========== 5. ONBOARD TEE TESTS ========== */
    // Verifies owner can activate teeWallet1 (asserting tees[0].active == true and nodesTypesStatus[FULLNODE].totalNodes == 1) while expecting "TEE not registered" for unregistered addresses, "TEE is already active" for double-activation, and revert when teeOperator1 attempts activation.

    function test_OnboardTEE() public {
        // Setup
        teeManagement.setVerifier(address(mockVerifier));
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);

        // Onboard
        vm.prank(teeOperator1);
        bool success = teeManagement.onboardTEE{
            value: STAKE_AMOUNT + ATTESTATION_FEE
        }(quoteBase, TeeManagement.Role.FULLNODE, "192.168.1.1:8080");

        assertTrue(success);
        assertEq(teeManagement.teeCount(), 1);
        assertEq(teeManagement.addtocountTee(teeWallet1), 0);

        // Verify TEE info
        TeeManagement.TEEInfo memory tee = teeManagement.getTee(0);

        assertEq(tee.teeWallet, teeWallet1);
        assertEq(tee.teeDelegate, teeOperator1);
        assertEq(tee.ipPort, "192.168.1.1:8080");
        assertEq(uint(tee.role), uint(TeeManagement.Role.FULLNODE));
        assertEq(tee.stake, STAKE_AMOUNT);
        assertFalse(tee.active);
        assertFalse(tee.isUpgrading);
    }

    function test_OnboardTEE_RevertIfDuplicate() public {
        // Setup
        teeManagement.setVerifier(address(mockVerifier));
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);

        // Onboard first time
        vm.prank(teeOperator1);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quoteBase,
            TeeManagement.Role.FULLNODE,
            "192.168.1.1:8080"
        );

        // Try to onboard again with same quote (same wallet)
        vm.prank(teeOperator2);
        vm.expectRevert("TEE already registered");
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quoteBase,
            TeeManagement.Role.FULLNODE,
            "192.168.1.2:8080"
        );
    }

    function test_OnboardTEE_RevertIfInsufficientFunds() public {
        teeManagement.setVerifier(address(mockVerifier));
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);

        vm.prank(teeOperator1);
        vm.expectRevert("Insufficient funds for stake and fee");
        teeManagement.onboardTEE{value: STAKE_AMOUNT - 0.1 ether}(
            quoteBase,
            TeeManagement.Role.FULLNODE,
            "192.168.1.1:8080"
        );
    }

    function test_OnboardTEE_RevertIfInactiveHash() public {
        teeManagement.setVerifier(address(mockVerifier));
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);

        vm.prank(teeOperator1);
        vm.expectRevert(
            "The app is not running the right app, or an obsolete one"
        );
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quoteBase,
            TeeManagement.Role.FULLNODE,
            "192.168.1.1:8080"
        );
    }

    /* ========== 6. ACTIVATE TEE TESTS ========== */
    // Verifies owner can activate teeWallet1 (asserting tees[0].active == true and nodesTypesStatus[FULLNODE].totalNodes == 1) while expecting "TEE not registered" for unregistered addresses, "TEE is already active" for double-activation, and revert when teeOperator1 attempts activation.

    function test_ActivateTee() public {
        // Onboard first
        _onboardTEE();

        // Activate
        teeManagement.activateTee(teeWallet1);

        TeeManagement.TEEInfo memory tee = teeManagement.getTee(0);
        assertTrue(tee.active);
        assertFalse(tee.isUpgrading);

        // Check counters
        (uint256 totalNodes, uint256 latestCode, ) = teeManagement
            .nodesTypesStatus(TeeManagement.Role.FULLNODE);
        assertEq(totalNodes, 1);
        assertEq(latestCode, 1);
    }

    function test_ActivateTee_OnlyOwner() public {
        _onboardTEE();

        vm.prank(teeOperator1);
        vm.expectRevert();
        teeManagement.activateTee(teeWallet1);
    }

    function test_ActivateTee_RevertIfAlreadyActive() public {
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        vm.expectRevert("TEE is already active");
        teeManagement.activateTee(teeWallet1);
    }

    function test_ActivateTee_RevertIfNotRegistered() public {
        vm.expectRevert("TEE not registered");
        teeManagement.activateTee(teeWallet1);
    }

    /* ========== 7. DEACTIVATE TEE TESTS ========== */
    // Tests both owner and teeOperator1 (delegate) can deactivate teeWallet1 (asserting tees[0].active == false and nodesTypesStatus[FULLNODE].totalNodes == 0) while expecting "TEE is not active" for already inactive TEEs and revert when teeOperator2 attempts unauthorized deactivation.

    function test_DeactivateTee() public {
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        // Deactivate
        teeManagement.deactivateTee(teeWallet1);

        TeeManagement.TEEInfo memory tee = teeManagement.getTee(0);
        assertFalse(tee.active);

        // Check counters decremented
        (uint256 totalNodes, uint256 latestCode, ) = teeManagement
            .nodesTypesStatus(TeeManagement.Role.FULLNODE);
        assertEq(totalNodes, 0);
        assertEq(latestCode, 0);
    }

    function test_DeactivateTee_ByDelegate() public {
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        // Delegate can deactivate
        vm.prank(teeOperator1);
        teeManagement.deactivateTee(teeWallet1);

        TeeManagement.TEEInfo memory tee = teeManagement.getTee(0);
        assertFalse(tee.active);
    }

    function test_DeactivateTee_RevertIfUnauthorized() public {
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        vm.prank(teeOperator2);
        vm.expectRevert("You are not authorized to de-activate TEE");
        teeManagement.deactivateTee(teeWallet1);
    }

    function test_DeactivateTee_RevertIfAlreadyInactive() public {
        _onboardTEE();

        vm.expectRevert("The TEE is already not active");
        teeManagement.deactivateTee(teeWallet1);
    }

    /* ========== 8. DESTAKE TESTS ========== */
    // Validates teeOperator1 (delegate) can withdraw stake after deactivation (asserting tees[0].stake == 0) while expecting "the TEE is not deactivated" if TEE is still active and "you are not the authorized delegate" when teeOperator2 attempts withdrawal.

    function test_DeStakeByDelegate() public {
        _onboardTEE();

        uint256 balanceBefore = teeOperator1.balance;

        // Destake
        vm.prank(teeOperator1);
        teeManagement.deStakeByDelegate(teeWallet1);

        uint256 balanceAfter = teeOperator1.balance;
        assertEq(balanceAfter - balanceBefore, STAKE_AMOUNT);

        // Verify stake is zero
        TeeManagement.TEEInfo memory tee = teeManagement.getTee(0);
        assertEq(tee.stake, 0);
    }

    function test_DeStakeByDelegate_RevertIfActive() public {
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        vm.prank(teeOperator1);
        vm.expectRevert("the TEE is not deactivated");
        teeManagement.deStakeByDelegate(teeWallet1);
    }

    function test_DeStakeByDelegate_RevertIfUnauthorized() public {
        _onboardTEE();

        vm.prank(teeOperator2);
        vm.expectRevert("you are not the authorized delegate");
        teeManagement.deStakeByDelegate(teeWallet1);
    }

    /* ========== 9. SLASH TEE TESTS ========== */
    // Tests owner can slash teeWallet1 (asserting tees[0].stake == 0, tees[0].active == false, and totalSlashedAmount increased by 1 ether) while vm.prank(teeOperator1) expects revert for unauthorized slashing.

    function test_SlashTEE() public {
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        uint256 totalSlashedBefore = teeManagement.totalSlashedAmount();

        // Slash
        teeManagement.slashTEE(teeWallet1);

        // Verify slashed
        TeeManagement.TEEInfo memory tee = teeManagement.getTee(0);
        assertEq(tee.stake, 0);
        assertFalse(tee.active);

        uint256 totalSlashedAfter = teeManagement.totalSlashedAmount();
        assertEq(totalSlashedAfter - totalSlashedBefore, STAKE_AMOUNT);
    }

    function test_SlashTEE_OnlyOwner() public {
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        vm.prank(teeOperator1);
        vm.expectRevert();
        teeManagement.slashTEE(teeWallet1);
    }

    /* ========== 10. UPGRADE HASH CODE TESTS ========== */
    // Verifies owner can upgrade from hashCodeBase to hashCodeUpgraded (asserting old hash becomes OBSOLETE/NONE, new hash becomes ACTIVE/FULLNODE, and totalNodesWithLatestCode == 0) while expecting revert from teeOperator1 and "Oldhash and Role mismatch" for role mismatches.

    function test_UpgradeHashCode() public {
        // Setup with old hash
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);

        // Upgrade to new hash
        teeManagement.upgradeHashCode(
            hashCodeUpgraded,
            hashCodeBase,
            TeeManagement.Role.FULLNODE
        );

        // Verify old hash is obsolete
        assertEq(
            uint(teeManagement.codeHashList(hashCodeBase)),
            uint(TeeManagement.CodeHashStatus.OBSOLETE)
        );
        assertEq(
            uint(teeManagement.validRoles(hashCodeBase)),
            uint(TeeManagement.Role.NONE)
        );

        // Verify new hash is active
        assertEq(
            uint(teeManagement.codeHashList(hashCodeUpgraded)),
            uint(TeeManagement.CodeHashStatus.ACTIVE)
        );
        assertEq(
            uint(teeManagement.validRoles(hashCodeUpgraded)),
            uint(TeeManagement.Role.FULLNODE)
        );
    }

    function test_UpgradeHashCode_ResetsLatestCodeCounter() public {
        // Onboard and activate a TEE with base hash
        teeManagement.setVerifier(address(mockVerifier));
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);

        vm.prank(teeOperator1);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quoteBase,
            TeeManagement.Role.FULLNODE,
            "192.168.1.1:8080"
        );
        teeManagement.activateTee(teeWallet2);

        // Verify counter is 1
        (, uint256 latestCodeBefore, ) = teeManagement.nodesTypesStatus(
            TeeManagement.Role.FULLNODE
        );
        assertEq(latestCodeBefore, 1);

        // Upgrade
        teeManagement.upgradeHashCode(
            hashCodeUpgraded,
            hashCodeBase,
            TeeManagement.Role.FULLNODE
        );

        // Verify latest code counter reset
        (, uint256 latestCodeAfter, ) = teeManagement.nodesTypesStatus(
            TeeManagement.Role.FULLNODE
        );
        assertEq(latestCodeAfter, 0);
    }

    function test_UpgradeHashCode_OnlyOwner() public {
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);

        vm.prank(teeOperator1);
        vm.expectRevert();
        teeManagement.upgradeHashCode(
            hashCodeUpgraded,
            hashCodeBase,
            TeeManagement.Role.FULLNODE
        );
    }

    function test_UpgradeHashCode_RevertIfRoleMismatch() public {
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);

        vm.expectRevert("Oldhash and Role mismatch");
        teeManagement.upgradeHashCode(
            hashCodeUpgraded,
            hashCodeBase,
            TeeManagement.Role.REPLICANODE
        );
    }

    /* ========== 11. TEE REQUEST UPGRADE TESTS ========== */
    // Tests teeOperator1 or teeWallet1 can request upgrade when 2 TEEs are active (asserting requestTeeUpgrade() returns true, first TEE becomes active == false, isUpgrading == true, and totalNodes decrements to 1 while expecting "Threshold doesn't allow tee to go offline" with insufficient nodes and "sender is not the TEE, or the TEE delegate" from teeOperator2.

    function test_RequestTeeUpgrade() public {
        // Onboard first TEE
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        // Onboard second TEE with different wallet
        teeManagement.addHash(hashCode2, TeeManagement.Role.FULLNODE);
        vm.prank(teeOperator2);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quote2,
            TeeManagement.Role.FULLNODE,
            "192.168.1.2:8080"
        );
        teeManagement.activateTee(teeWallet2);

        // Now we have 2 active TEEs and threshold is 1, so totalNodes > threshold
        (uint256 totalNodes, , ) = teeManagement.nodesTypesStatus(
            TeeManagement.Role.FULLNODE
        );
        assertEq(totalNodes, 2);

        // Request upgrade for first TEE
        vm.prank(teeOperator1);
        bool success = teeManagement.requestTeeUpgrade(teeWallet1);

        assertTrue(success);

        // Verify first TEE state
        TeeManagement.TEEInfo memory tee = teeManagement.getTee(0);
        assertFalse(tee.active);
        assertTrue(tee.isUpgrading);

        // Verify counter decremented
        (totalNodes, , ) = teeManagement.nodesTypesStatus(
            TeeManagement.Role.FULLNODE
        );
        assertEq(totalNodes, 1);
    }

    function test_RequestTeeUpgrade_ByTeeWallet() public {
        // Onboard first TEE
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        // Onboard second TEE with same hash
        teeManagement.addHash(hashCode2, TeeManagement.Role.FULLNODE);
        vm.prank(teeOperator2);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quote2,
            TeeManagement.Role.FULLNODE,
            "192.168.1.2:8080"
        );
        teeManagement.activateTee(teeWallet2);

        // TEE wallet itself can request upgrade
        vm.prank(teeWallet1);
        bool success = teeManagement.requestTeeUpgrade(teeWallet1);
        assertTrue(success);
    }

    function test_RequestTeeUpgrade_RevertIfBelowThreshold() public {
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);
        teeManagement.setFullNodeThreshold(2); // Require 2 nodes but only have 1

        vm.prank(teeOperator1);
        vm.expectRevert("Threshold doesn't allow tee to go offline");
        teeManagement.requestTeeUpgrade(teeWallet1);
    }

    function test_RequestTeeUpgrade_RevertIfUnauthorized() public {
        _onboardTEE();
        teeManagement.activateTee(teeWallet1);

        vm.prank(teeOperator2);
        vm.expectRevert("sender is not the TEE, or the TEE delegate");
        teeManagement.requestTeeUpgrade(teeWallet1);
    }

    /* ========== 12. TEE UPGRADED TESTS ========== */
    // Validates teeOperator1 can complete upgrade for teeWallet1 using quoteUpgraded after requesting upgrade (asserting active == true, isUpgrading == false, upgradeCounter == 1, totalNodes == 2, totalNodesWithLatestCode == 1) while expecting "The tee didn't request an upgrade" without prior request and "Not authorized address" from unauthorized address 0x999.

    function test_TeeUpgraded() public {
        // Setup: onboard with base hash, activate, upgrade hash, request upgrade, then upgrade
        teeManagement.setVerifier(address(mockVerifier));
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
        teeManagement.addHash(hashCode2, TeeManagement.Role.FULLNODE); // Add second hash
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);

        // Onboard first TEE with base version
        vm.prank(teeOperator1);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quoteBase,
            TeeManagement.Role.FULLNODE,
            "192.168.1.1:8080"
        );
        teeManagement.activateTee(teeWallet1);

        // Onboard second TEE
        vm.prank(teeOperator2);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quote2,
            TeeManagement.Role.FULLNODE,
            "192.168.1.2:8080"
        );
        teeManagement.activateTee(teeWallet2);

        // Upgrade hash code (marks base as obsolete, upgraded as active)
        teeManagement.upgradeHashCode(
            hashCodeUpgraded,
            hashCodeBase,
            TeeManagement.Role.FULLNODE
        );

        // Request upgrade for first TEE
        vm.prank(teeOperator1);
        teeManagement.requestTeeUpgrade(teeWallet1);

        // Now perform the upgrade with upgraded quote
        vm.prank(teeOperator1);
        teeManagement.teeUpgraded(quoteUpgraded, teeWallet1);

        // Verify first TEE state
        TeeManagement.TEEInfo memory tee = teeManagement.getTee(0);
        assertTrue(tee.active);
        assertFalse(tee.isUpgrading);
        assertEq(tee.upgradeCounter, 1);

        // Verify counters (2 active TEEs, 1 on latest code)
        (uint256 totalNodes, uint256 latestCode, ) = teeManagement
            .nodesTypesStatus(TeeManagement.Role.FULLNODE);
        assertEq(totalNodes, 2);
        assertEq(latestCode, 1);
    }

    function test_TeeUpgraded_RevertIfNotUpgrading() public {
        // Onboard and activate but don't request upgrade
        teeManagement.setVerifier(address(mockVerifier));
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
        teeManagement.addHash(hashCodeUpgraded, TeeManagement.Role.FULLNODE);
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);

        vm.prank(teeOperator1);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quoteBase,
            TeeManagement.Role.FULLNODE,
            "192.168.1.1:8080"
        );

        teeManagement.activateTee(teeWallet1);

        // Upgrade the hash to make latestCode = false
        teeManagement.upgradeHashCode(
            hashCodeUpgraded,
            hashCodeBase,
            TeeManagement.Role.FULLNODE
        );

        // Try to upgrade without requesting
        vm.prank(teeOperator1);
        vm.expectRevert("The tee didn't request an upgrade");
        teeManagement.teeUpgraded(quoteUpgraded, teeWallet1);
    }

    function test_TeeUpgraded_RevertIfUnauthorized() public {
        // Setup upgrade scenario
        teeManagement.setVerifier(address(mockVerifier));
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
        teeManagement.addHash(hashCode2, TeeManagement.Role.FULLNODE); // Add second hash
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);

        vm.prank(teeOperator1);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quoteBase,
            TeeManagement.Role.FULLNODE,
            "192.168.1.1:8080"
        );
        teeManagement.activateTee(teeWallet1);

        // Onboard second TEE
        vm.prank(teeOperator2);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quote2,
            TeeManagement.Role.FULLNODE,
            "192.168.1.2:8080"
        );
        teeManagement.activateTee(teeWallet2);

        // Upgrade hash and request upgrade
        teeManagement.upgradeHashCode(
            hashCodeUpgraded,
            hashCodeBase,
            TeeManagement.Role.FULLNODE
        );

        vm.prank(teeOperator1);
        teeManagement.requestTeeUpgrade(teeWallet1);

        // Try to upgrade from unauthorized address (different operator)
        address unauthorized = address(0x999);
        vm.prank(unauthorized);
        vm.expectRevert("Not authorized address");
        teeManagement.teeUpgraded(quoteUpgraded, teeWallet1);
    }

    /* ========== HELPER FUNCTIONS ========== */

    function _onboardTEE() internal {
        teeManagement.setVerifier(address(mockVerifier));
        teeManagement.addHash(hashCodeBase, TeeManagement.Role.FULLNODE);
        teeManagement.setStake(TeeManagement.Role.FULLNODE, STAKE_AMOUNT);

        vm.prank(teeOperator1);
        teeManagement.onboardTEE{value: STAKE_AMOUNT + ATTESTATION_FEE}(
            quoteBase,
            TeeManagement.Role.FULLNODE,
            "192.168.1.1:8080"
        );
    }

    function _onboardSecondTEE() internal {
        // Not needed - both quotes have same wallet
    }

    function _setupForUpgrade() internal {
        // No longer needed - tests implement inline
    }

    // Receive function to accept ETH
    receive() external payable {}
}
