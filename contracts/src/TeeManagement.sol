// SPDX-License-Identifier: MIT
pragma solidity ^0.8.19;

import "@openzeppelin/contracts-upgradeable/access/OwnableUpgradeable.sol";
import "@openzeppelin/contracts/utils/ReentrancyGuard.sol";
import "@openzeppelin/contracts-upgradeable/proxy/utils/Initializable.sol";
import "@openzeppelin/contracts-upgradeable/proxy/utils/UUPSUpgradeable.sol";
import "../src/IAutomataDcapAttestationFee.sol";
import "./TDXQuoteVals.sol";
import "./TDXQuoteLib.sol";

contract TeeManagement is Initializable, OwnableUpgradeable, ReentrancyGuard, UUPSUpgradeable, TDXQuoteVals {
    // Possible roles a TEE can have, note these are static, if we want to add more roles we should use something other than enum
    enum Role {
        NONE,
        FULLNODE,
        REPLICANODE,
        PROVER
    }

    enum CodeHashStatus {
        NONE,
        OBSOLETE,
        ACTIVE
    }

    struct NodeStatus {
        uint256 totalNodes;
        uint256 totalNodesWithLatestCode;
        uint256 threshold;
    }

    struct UpgradeDuration {
        uint256 start;
        uint256 end;
    }

    // Detailed TEE metadata
    struct TEEInfo {
        address teeWallet; // TEE wallet address (attested enclave wallet)
        address payable teeDelegate; // Delegate who can withdraw stake
        string ipPort; // TEE network endpoint
        bytes32 pkX; //TEE public key x-coordinate
        bytes32 pkY; // TEE public key y-coordinate
        bytes32 deviceId; //device-id param (upgrade revision)
        Role role; // TEE role
        uint256 stake; // Amount of staked ETH
        bool active; // Is the TEE active
        bytes hashCode; // in other words mrConfig (upgrade revision)
        uint256 upgradeCounter; // how many upgrades have been performed (upgrade revision)
        bool latestCode; // is this Tee running the latest code hash (upgrade revision)
        bytes32 mrAggregated;
        // uint256 onboardedOn; //date & time
        // uint256 activeOn; //date & time
        // uint256 outdatedSince; //date & time
        // uint256 deactivatedOn; //time stamp
        bool isUpgrading; // is the tee upgrading (requested to upgrade, the upgrade is approved and went offline, and waiting fot it to come back online)
        bool rejected; // whether the TEE onboard has been rejected by the owner
        uint256 deactReqOn; // timestamp of when the delegate or tee requested deactivation
    }

    IAutomataDcapAttestationFee public dcapVerifier; // External verifier contract (Automata)

    uint256 public teeCount = 0; // Counter for registered TEEs
    mapping(uint256 id => TEEInfo) internal tees; // Main TEE registry, when a TEE is onboarded the TEE is added here after the addtocountTee is incremented and the ID known
    mapping(address wallet => uint256 teeId) public addtocountTee; // Maps wallet address to TEE id, when a TEE is onboarded this counter determines the TEE ID.

    // new update for upgrading

    mapping(Role role => NodeStatus) public nodesTypesStatus;

    mapping(bytes => CodeHashStatus) public codeHashList; // these are the hashes that are obsolete and require updating

    mapping(address => mapping(uint256 => UpgradeDuration))
        public upgradeDuration; // tee wallet -> tee upgrade revision -> upgrade duration

    // upgrade role -> hash -> old hash ====> validRoles should change to the new hash upgrade status per role. this all should be called by a function onlyowner

    address[] public activeTeeAdd; // when a TEE becomes active its address is added here
    address[] public slashedTees; // when a TEE is slashed
    uint256 public totalSlashedAmount; // Total ETH slashed from TEEs

    mapping(bytes => Role) public validRoles; // Valid roles mapped to Mrconfig hashes
    mapping(Role => uint256) public stakeAmount; // Required stake per role
    mapping(Role => uint256) public cooldownTime; // Cooldown duration per role

    event TeeRegistered(
        address indexed teeAddress,
        string ipPort,
        bytes32 pkX,
        bytes32 pkY,
        Role role,
        uint256 stake,
        bool active
    );
    event TeeDeactivated(uint256 indexed id);

    /// @custom:oz-upgrades-unsafe-allow constructor
    constructor() {
        _disableInitializers();
    }

    function initialize() public initializer {
        __Ownable_init(msg.sender);

        userDataOffset = 28;
        userDataLen = 20;

        mrtdOffset = 184;
        mrtdLen = 48;

        rtmr0Offset = 376;
        rtmr0Len = 48;

        rtmr1Offset = 424;
        rtmr1Len = 48;

        rtmr2Offset = 472;
        rtmr2Len = 48;

        rtmr3Offset = 520;
        rtmr3Len = 48;

        reportDataOffset = 568;
        reportDataLen = 64;

        rdAddressOffset = 568;
        rdAddressLen = 42;

        mrconfigOffset = 232;
        mrconfigLen = 48;

        mrownerOffset = 280;
        mrownerLen = 48;

        mrownerconfigOffset = 328;
        mrownerconfigLen = 48;

        pkOffset = 700;
        pkLen = 64;

        tdattOffset = 328;
        tdattLen = 8;

        xfamOffset = 336;
        xfamLen = 8;

        teeTcbSvnOffset = 344;
        teeTcbSvnLen = 16;

        // Initialize node thresholds
        nodesTypesStatus[Role.FULLNODE].threshold = 1;
        nodesTypesStatus[Role.REPLICANODE].threshold = 1;
        nodesTypesStatus[Role.PROVER].threshold = 1;

        // Initialize cooldown times (1 day default)
        cooldownTime[Role.FULLNODE] = 1 days;
        cooldownTime[Role.REPLICANODE] = 1 days;
        cooldownTime[Role.PROVER] = 1 days;
    }

    // Get TEE info by id
    function getTee(uint256 id) external view returns (TEEInfo memory) {
        return tees[id];
    }

    // Set the DCAP verifier contract (external verifier)
    function setVerifier(address _verifier) external onlyOwner {
        dcapVerifier = IAutomataDcapAttestationFee(_verifier);
    }

    // Internal call to Automata for quote verification
    function verifyAttestation(
        bytes calldata quote
    ) internal returns (bool, bytes memory) {
        require(address(dcapVerifier) != address(0), "verifier not set");
        return dcapVerifier.verifyAndAttestOnChain(quote);
    }

    // Register a 48-byte code hash under a given role
    function addHash(bytes memory codeHash, Role role) external onlyOwner {
        require(codeHash.length == 48, "Hash must be 48 bytes");
        validRoles[codeHash] = role;
        codeHashList[codeHash] = CodeHashStatus.ACTIVE;
    }

    // Set stake amount required for a given role
    function setStake(Role teeRole, uint256 amount) external onlyOwner {
        stakeAmount[teeRole] = amount;
    }

    // Set cooldown time for a given role (in days)
    function setCooldownTime(Role role, uint256 _days) external onlyOwner {
        
        cooldownTime[role] = _days * 1 days;
    }

    // Verify if codeHash exists
    function verifyHash(bytes memory codeHash) internal view returns (Role) {
        require(
            codeHashList[codeHash] == CodeHashStatus.ACTIVE,
            "The code hash is inactive"
        );

        Role role = validRoles[codeHash];

        return role;
    }

    // Verify if codeHash matches expected role
    function verifyRole(
        bytes memory codeHash,
        Role role
    ) internal view returns (bool) {
        require(
            codeHashList[codeHash] == CodeHashStatus.ACTIVE,
            "This code is not active"
        );
        require(validRoles[codeHash] == role, "Role doesn't match");
        return true;
    }

    // Confiscate stake from a misbehaving TEE
    function slashTEE(address teeAddr) external onlyOwner {
        uint256 teeId = addtocountTee[teeAddr];
        totalSlashedAmount += tees[teeId].stake;
        tees[teeId].stake = 0;

        // Deactivate the TEE if it's currently active
        if (tees[teeId].active) {
            deactivateTee(teeAddr);
        }

        slashedTees.push(teeAddr);
    }

    // Withdraw slashed funds to a specified address
    function withdrawSlashedFunds(
        address payable recipient,
        uint256 amount
    ) external onlyOwner nonReentrant {
        require(recipient != address(0), "Invalid recipient address");
        require(amount > 0, "Amount must be greater than zero");
        require(amount <= totalSlashedAmount, "Insufficient slashed funds");

        totalSlashedAmount -= amount;

        (bool success, ) = recipient.call{value: amount}("");
        require(success, "Transfer failed");
    }

    // Remove TEE from registry (not yet implemented)
    function removeTEE(address teeAddr) external onlyOwner {
        // Not implemented
    }

    // Reject a TEE onboard request
    function rejectOnboard(address teeAddr) external onlyOwner {
        uint256 teeId = addtocountTee[teeAddr];
        require(
            teeId < teeCount || (teeId == 0 && tees[0].teeWallet == teeAddr),
            "TEE not registered"
        );
        require(!tees[teeId].active, "TEE is already active");
        require(!tees[teeId].rejected, "TEE is already rejected");

        tees[teeId].rejected = true;
    }

    // Onboard a new TEE into the network
    function onboardTEE(
        bytes calldata quote,
        Role role,
        string memory teeIpPort
    ) external payable nonReentrant returns (bool success) {
        // Extract TEE wallet address from quote
        string memory raddBytes = string(
            TDXQuoteLib.slice(quote, rdAddressOffset, rdAddressLen)
        );
        address radd = TDXQuoteLib.hexStringToAddress(raddBytes);

        // Check for duplicate registration
        require(
            addtocountTee[radd] == 0 &&
                (teeCount == 0 || tees[0].teeWallet != radd),
            "TEE already registered"
        );

        // Validate IP port string
        require(bytes(teeIpPort).length > 0, "Invalid IP port");
        require(
            stakeAmount[role] < msg.value,
            "Insufficient funds for stake and fee"
        ); // the reason msg.value should be greater the stake amount is to make sure there's some eth to pay for the Automata fee

        bytes memory codeHash = getMRCONFIG(quote);
        require(
            codeHashList[codeHash] == CodeHashStatus.ACTIVE,
            "The app is not running the right app, or an obsolete one"
        );

        require(validRoles[codeHash] == role, "Role and hash do not match");

        bytes32 x;
        bytes32 y;
        (x, y) = TDXQuoteLib.extractEnclavePublicKey(quote, pkOffset);

        bytes32 deviceId = getDeviceID(getUserData(quote));

        // DCAP verifier commented out for testing
        // uint256 feePortion = msg.value - stakeAmount[role];
        // (bool ok, ) = dcapVerifier.verifyAndAttestOnChain{value: feePortion}(
        //     quote
        // ); // the fee needs to be transferred, and the balance amount needs to be sent back from automata
        // require(ok, "Attestation failed");

        bytes memory mrtd = getMRTD(quote);
        bytes memory rtmr0 = getRTMR0(quote);
        bytes memory rtmr1 = getRTMR1(quote);
        bytes memory rtmr2 = getRTMR2(quote);
        bytes memory rtmr3 = getRTMR3(quote);
        bytes memory mrowner = getMROWNER(quote);
        bytes memory mrownerconfig = getMROWNERCONFIG(quote);

        bytes32 mraggregated = getMrAggregated(
            mrtd,
            rtmr0,
            rtmr1,
            rtmr2,
            rtmr3,
            codeHash,
            mrowner,
            mrownerconfig
        );

        tees[teeCount] = TEEInfo(
            radd,
            payable(msg.sender),
            teeIpPort,
            x,
            y,
            deviceId,
            role,
            stakeAmount[role],
            false,
            codeHash,
            0,
            true,
            mraggregated,
            false,
            false,
            0
        );
        addtocountTee[radd] = teeCount;

        // Emit registration event
        emit TeeRegistered(
            radd,
            teeIpPort,
            x,
            y,
            role,
            stakeAmount[role],
            false
        );

        teeCount++;
        return true;
    }

    function deStakeByDelegate(address teeAddress) external nonReentrant {
        uint256 teeId = addtocountTee[teeAddress];
        require(
            tees[teeId].teeDelegate == msg.sender,
            "you are not the authorized delegate"
        );
        require(!tees[teeId].active, "the TEE is not deactivated");
        require(
            block.timestamp - tees[teeId].deactReqOn >= cooldownTime[tees[teeId].role],
            "Cooldown period has not elapsed"
        );

        uint256 stakeAmountToWithdraw = tees[teeId].stake;

        // Set stake to 0 before external call (CEI pattern)
        tees[teeId].stake = 0;

        (bool success, ) = msg.sender.call{value: stakeAmountToWithdraw}("");
        require(success, "Transfer failed");
    }

    // Admin activates TEE
    function activateTee(address teeAddress) external onlyOwner {
        uint256 teeId = addtocountTee[teeAddress];
        require(
            teeId < teeCount || (teeId == 0 && tees[0].teeWallet == teeAddress),
            "TEE not registered"
        );
        require(!tees[teeId].active, "TEE is already active");

        tees[teeId].active = true;
        activeTeeAdd.push(teeAddress);

        // get the tee role
        if (tees[teeId].role == Role.FULLNODE) {
            require(
                tees[teeId].stake >= stakeAmount[Role.FULLNODE],
                "The staked amount is less than that of the role"
            );
            nodesTypesStatus[Role.FULLNODE].totalNodes++;
            if (tees[teeId].latestCode == true) {
                nodesTypesStatus[Role.FULLNODE].totalNodesWithLatestCode++;
            }
        } else if (tees[teeId].role == Role.REPLICANODE) {
            // check the replica role stake amount is equal or greater than the required stake
            require(
                tees[teeId].stake >= stakeAmount[Role.REPLICANODE],
                "The staked amount is less than that of the role"
            );
            nodesTypesStatus[Role.REPLICANODE].totalNodes++;
            if (tees[teeId].latestCode == true) {
                nodesTypesStatus[Role.REPLICANODE].totalNodesWithLatestCode++;
            }
        } else if (tees[teeId].role == Role.PROVER) {
            // check the prover role stake amount is equal or greater than the required stake
            require(
                tees[teeId].stake >= stakeAmount[Role.PROVER],
                "The staked amount is less than that of the role"
            );
            nodesTypesStatus[Role.PROVER].totalNodes++;
            if (tees[teeId].latestCode == true) {
                nodesTypesStatus[Role.PROVER].totalNodesWithLatestCode++;
            }
        } else {
            revert("The role didn't match");
        }
    }

    // Allow authorized party to deactivate TEE
    function deactivateTee(address deTee) public {
        uint256 teeId = addtocountTee[deTee];
        require(
            tees[teeId].teeDelegate == msg.sender || msg.sender == owner(),
            "You are not authorized to de-activate TEE"
        );
        require(tees[teeId].active, "The TEE is already not active");

        tees[teeId].active = false;
        tees[teeId].deactReqOn = block.timestamp;

        // Remove from activeTeeAdd array
        for (uint256 i = 0; i < activeTeeAdd.length; i++) {
            if (activeTeeAdd[i] == deTee) {
                activeTeeAdd[i] = activeTeeAdd[activeTeeAdd.length - 1];
                activeTeeAdd.pop();
                break;
            }
        }

        if (tees[teeId].role == Role.FULLNODE) {
            nodesTypesStatus[Role.FULLNODE].totalNodes--;
            if (tees[teeId].latestCode) {
                nodesTypesStatus[Role.FULLNODE].totalNodesWithLatestCode--;
            }
        } else if (tees[teeId].role == Role.REPLICANODE) {
            nodesTypesStatus[Role.REPLICANODE].totalNodes--;
            if (tees[teeId].latestCode) {
                nodesTypesStatus[Role.REPLICANODE].totalNodesWithLatestCode--;
            }
        } else if (tees[teeId].role == Role.PROVER) {
            nodesTypesStatus[Role.PROVER].totalNodes--;
            if (tees[teeId].latestCode) {
                nodesTypesStatus[Role.PROVER].totalNodesWithLatestCode--;
            }
        }
    }

    // ***** UPGRADE: start *******
    function upgradeHashCode(
        bytes memory newHash,
        bytes memory oldHash,
        Role role
    ) public onlyOwner {
        // recieves new hash for a role
        // needs to check if threshold could handle an upgrade
        // if threshold cant handle an upgrade the upgrade goes into a pending state
        //codeHashList oldHash to become CodeHashStatus.OBSOLETE
        //codeHashList newHash to become CodeHashStatus.ACTIVE
        //validRoles[oldHash] = Role.NONE
        //validRoles[newHash] = role

        //tees outDatedSince to be set to the block time

        require(validRoles[oldHash] != Role.NONE, "Code hash doesn't exist");
        require(validRoles[oldHash] == role, "Oldhash and Role mismatch");

        validRoles[oldHash] = Role.NONE;
        validRoles[newHash] = role;

        codeHashList[oldHash] = CodeHashStatus.OBSOLETE;
        codeHashList[newHash] = CodeHashStatus.ACTIVE;

        // TeeInfo in tees to be reflected. loop through the tees mapping
        for (uint256 i = 0; i < teeCount; i++) {
            if (tees[i].role == role) {
                if (keccak256(tees[i].hashCode) == keccak256(oldHash)) {
                    tees[i].latestCode = false;
                }
            }
        }

        if (role == Role.FULLNODE) {
            nodesTypesStatus[Role.FULLNODE].totalNodesWithLatestCode = 0;
        }

        if (role == Role.REPLICANODE) {
            nodesTypesStatus[Role.REPLICANODE].totalNodesWithLatestCode = 0;
        }

        if (role == Role.PROVER) {
            nodesTypesStatus[Role.PROVER].totalNodesWithLatestCode = 0;
        }
    }

    function requestTeeUpgrade(address teeAddress) external returns (bool) {
        TEEInfo storage tee = tees[addtocountTee[teeAddress]];

        require(
            (msg.sender == tee.teeDelegate) || (msg.sender == teeAddress),
            "sender is not the TEE, or the TEE delegate"
        );

        // is tee not active
        if (!tee.active) {
            return true;
        }

        if (tee.role == Role.FULLNODE) {
            require(
                nodesTypesStatus[Role.FULLNODE].totalNodes >
                    nodesTypesStatus[Role.FULLNODE].threshold,
                "Threshold doesn't allow tee to go offline"
            );

            tee.active = false;
            nodesTypesStatus[Role.FULLNODE].totalNodes -= 1;
            tee.isUpgrading = true;
            upgradeDuration[teeAddress][tee.upgradeCounter + 1].start = block
                .timestamp;
            return true;
        } else if (tee.role == Role.REPLICANODE) {
            require(
                nodesTypesStatus[Role.REPLICANODE].totalNodes >
                    nodesTypesStatus[Role.REPLICANODE].threshold,
                "Threshold doesn't allow tee to go offline"
            );

            tee.active = false;
            nodesTypesStatus[Role.REPLICANODE].totalNodes -= 1;
            tee.isUpgrading = true;
            return true;
        } else if (tee.role == Role.PROVER) {
            require(
                nodesTypesStatus[Role.PROVER].totalNodes >
                    nodesTypesStatus[Role.PROVER].threshold,
                "Threshold doesn't allow tee to go offline"
            );

            tee.active = false;
            nodesTypesStatus[Role.PROVER].totalNodes -= 1;
            tee.isUpgrading = true;
            return true;
        } else {
            revert("No role to upgrade");
        }
    }

    function teeUpgraded(bytes calldata newQuote, address teeWallet) external {
        TEEInfo storage tee = tees[addtocountTee[teeWallet]];

        require(!tee.latestCode, "Tee is already running the latest code");
        require(
            msg.sender == teeWallet || msg.sender == tee.teeDelegate,
            "Not authorized address"
        );
        require(tee.isUpgrading, "The tee didn't request an upgrade");

        string memory raddBytes = string(
            TDXQuoteLib.slice(newQuote, rdAddressOffset, rdAddressLen)
        );
        address radd = TDXQuoteLib.hexStringToAddress(raddBytes);

        require(radd == teeWallet, "The Tee wallet doesn't match");

        bytes memory codeHash = getMRCONFIG(newQuote);

        require(
            verifyRole(codeHash, tee.role),
            "Role of the new tee doesn't match previous tee"
        );

        // DCAP verifier commented out for testing
        // (bool ok, ) = dcapVerifier.verifyAndAttestOnChain(newQuote);
        // require(ok, "Attestation failed");

        // check userData is the same
        require(
            tee.deviceId == getDeviceID(getUserData(newQuote)),
            "The device-ID doesn't match"
        );

        // increment the tees[].upgradecounter
        tee.upgradeCounter += 1;

        // isUpgrading is false
        tee.isUpgrading = false;
        // activate the tee
        tee.active = true;
        // setting the timer for when the upgrade is completed
        upgradeDuration[teeWallet][tee.upgradeCounter].end = block.timestamp;

        // increment count'role'node and latest code counter
        if (tee.role == Role.FULLNODE) {
            nodesTypesStatus[Role.FULLNODE].totalNodes++;
            nodesTypesStatus[Role.FULLNODE].totalNodesWithLatestCode++;
        } else if (tee.role == Role.REPLICANODE) {
            nodesTypesStatus[Role.REPLICANODE].totalNodes++;
            nodesTypesStatus[Role.REPLICANODE].totalNodesWithLatestCode++;
        } else if (tee.role == Role.PROVER) {
            nodesTypesStatus[Role.PROVER].totalNodes++;
            nodesTypesStatus[Role.PROVER].totalNodesWithLatestCode++;
        } else {
            revert("Something is wrong with the roles");
        }
    }

    function setFullNodeThreshold(uint256 threshold) public onlyOwner {
        // sets the full node
        require(threshold > 0, "Threshold must be greater than 0");
        nodesTypesStatus[Role.FULLNODE].threshold = threshold;
    }

    function setReplicaThreshold(uint256 threshold) public onlyOwner {
        // sets the replica node threshold
        require(threshold > 0, "Threshold must be greater than 0");
        nodesTypesStatus[Role.REPLICANODE].threshold = threshold;
    }

    function setProverThreshold(uint256 threshold) public onlyOwner {
        // sets the prover node threshold
        require(threshold > 0, "Threshold must be greater than 0");
        nodesTypesStatus[Role.PROVER].threshold = threshold;
    }

    // ***** UPGRADE: end ******

    function _authorizeUpgrade(address newImplementation) internal override onlyOwner {}

    // Extract MRCONFIG (48 bytes) from quote
    function getMRCONFIG(
        bytes memory quote
    ) internal view returns (bytes memory) {
        require(
            quote.length >= mrconfigOffset + mrconfigLen,
            "quote too short"
        );
        bytes memory out = TDXQuoteLib.slice(
            quote,
            mrconfigOffset,
            mrconfigLen
        );
        return out;
    }

    function getMROWNER(
        bytes memory quote
    ) internal view returns (bytes memory) {
        require(
            quote.length >= mrconfigOffset + mrconfigLen,
            "quote too short"
        );
        bytes memory out = TDXQuoteLib.slice(quote, mrownerOffset, mrownerLen);
        return out;
    }

    function getMROWNERCONFIG(
        bytes memory quote
    ) internal view returns (bytes memory) {
        require(
            quote.length >= mrownerconfigOffset + mrownerconfigLen,
            "quote too short"
        );
        bytes memory out = TDXQuoteLib.slice(
            quote,
            mrownerconfigOffset,
            mrownerconfigLen
        );
        return out;
    }

    function getDeviceID(
        bytes memory userdata
    ) internal pure returns (bytes32) {
        return sha256(abi.encodePacked(userdata));
    }

    function getUserData(
        bytes memory quote
    ) internal view returns (bytes memory) {
        require(
            quote.length >= userDataOffset + userDataLen,
            "quote too short"
        );

        bytes memory out = TDXQuoteLib.slice(
            quote,
            userDataOffset,
            userDataLen
        );

        return out;
    }

    // isAllowed function will be used to link a quote sent by tee operator to Bootinfo sent from Dstackkms and Dstackapp
    // DeviceID better be calculated on tee registration rather than in this function to reduce the hashing computations
    function isAllowed(
        bytes32 DeviceId,
        bytes32 Mraggregated
    ) external view returns (bool) {
        for (uint256 i = 0; i < teeCount; i++) {
            if (tees[i].deviceId == DeviceId) {
                if (tees[i].mrAggregated == Mraggregated) {
                    if (tees[i].active) {
                        return true;
                    } else {
                        return false;
                    }
                } else {
                    return false;
                }
            }
        }

        revert(
            "Either: No matching tee found, deviceID/Mraggregated mismatch  "
        );
    }

    // Extract RTMR0 (48 bytes) from TDX quote

    function getRTMR0(bytes memory quote) internal view returns (bytes memory) {
        require(quote.length >= rtmr0Offset + rtmr0Len, "quote too short");
        bytes memory out = TDXQuoteLib.slice(quote, rtmr0Offset, rtmr0Len);
        return out;
    }

    // Extract RTMR1 (48 bytes) from TDX quote

    function getRTMR1(bytes memory quote) internal view returns (bytes memory) {
        require(quote.length >= rtmr1Offset + rtmr1Len, "quote too short");
        bytes memory out = TDXQuoteLib.slice(quote, rtmr1Offset, rtmr1Len);
        return out;
    }

    // Extract RTMR2 (48 bytes) from TDX quote

    function getRTMR2(bytes memory quote) internal view returns (bytes memory) {
        require(quote.length >= rtmr2Offset + rtmr2Len, "quote too short");
        bytes memory out = TDXQuoteLib.slice(quote, rtmr2Offset, rtmr2Len);
        return out;
    }

    // Extract RTMR3 (48 bytes) from TDX quote

    function getRTMR3(bytes memory quote) internal view returns (bytes memory) {
        require(quote.length >= rtmr3Offset + rtmr3Len, "quote too short");
        bytes memory out = new bytes(rtmr3Len);
        for (uint256 i = 0; i < rtmr3Len; i++) {
            out[i] = quote[rtmr3Offset + i];
        }
        return out;
    }

    function getMRTD(bytes memory quote) internal view returns (bytes memory) {
        require(quote.length >= mrtdOffset + mrtdLen, "quote too short");
        bytes memory out = TDXQuoteLib.slice(quote, mrtdOffset, mrtdLen);
        return out;
    }

    function getMrAggregated(
        bytes memory mrtd,
        bytes memory rtmr0,
        bytes memory rtmr1,
        bytes memory rtmr2,
        bytes memory rtmr3,
        bytes memory mrConfigId,
        bytes memory mrOwner,
        bytes memory mrOwnerConfig
    ) internal pure returns (bytes32) {
        return
            sha256(
                abi.encodePacked(
                    mrtd,
                    rtmr0,
                    rtmr1,
                    rtmr2,
                    rtmr3,
                    mrConfigId,
                    mrOwner,
                    mrOwnerConfig
                )
            );
    }

    uint256[50] private __gap;
}
