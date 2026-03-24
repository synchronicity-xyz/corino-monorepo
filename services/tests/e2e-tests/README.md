# TEE Management E2E Tests

## Overview

This directory contains comprehensive end-to-end tests for the TEE (Trusted Execution Environment) management integration with Lit Protocol key generation and retrieval services.

## Test Suite Structure

### Core Test Files

- **`sepolia_e2e_tests.rs`** - Main TEE contract integration tests
- **`common.rs`** - Shared utilities, service management, and TEE helpers
- **`.env.key-generation`** - Test configuration for key generation service
- **`.env.key-retrieval`** - Test configuration for key retrieval service

### Test Scenarios

1. **`test_sepolia_contract_e2e_basic()`**
   - Basic service startup and health checks
   - Verifies service orchestration infrastructure

2. **`test_tee_contract_access_control()`**
   - Tests key generation with TEE access control
   - Verifies `isTeeActive` function integration
   - Validates access control conditions in generated keys

3. **`test_full_tee_key_generation_flow()`**
   - Complete end-to-end flow testing
   - Key generation → encryption → webhook broadcast → retrieval
   - Tests both authorized and unauthorized access scenarios

4. **`test_tee_lifecycle_access_control_scenarios()`**
   - Comprehensive TEE lifecycle state testing
   - Multiple address scenarios (active, invalid, unregistered)
   - Contract ABI validation

## TEE Management Contract Integration

### Contract Details
- **Address**: `0xfad92cd9af27e200a81102fa64a83c9e57104f3c` (Sepolia testnet)
- **Function**: `isTeeActive(address) → bool`
- **Purpose**: Validates that an address controls an active, registered TEE

### Contract Architecture
The TEE management system consists of multiple smart contracts:

- **TeeManagement.sol** - Main orchestrator for TEE registration and lifecycle
- **TDXQuoteLib.sol** - Intel TDX quote parsing and validation
- **TDXQuoteVals.sol** - Configurable quote field offsets
- **IAutomataDcapAttestationFEE.sol** - External DCAP verification interface
- **Standard OpenZeppelin contracts** - Ownable, ReentrancyGuard, Context

### TEE Lifecycle States
1. **Unregistered** - Address not in TEE registry
2. **Registered** - TEE onboarded with valid TDX attestation and stake
3. **Active** - Admin-activated TEE that can participate in network
4. **Inactive** - Deactivated TEE (by owner, delegate, or admin)
5. **Slashed** - Misbehaving TEE with confiscated stake

## Running Tests

### Prerequisites
1. **Lit Protocol Credentials**:
   ```env
   PKP_PUBLIC_KEY=0x...
   PKP_ETH_ADDRESS=0x...
   ETHEREUM_PRIVATE_KEY=0x...
   ```

2. **TEE Registration**: Valid TEE must be registered and activated on contract

### Test Commands
```bash
# Run all TEE tests
cargo test --package e2e-tests -- --ignored --nocapture

# Run specific test scenarios
cargo test test_tee_contract_access_control -- --ignored --nocapture
cargo test test_full_tee_key_generation_flow -- --ignored --nocapture
cargo test test_tee_lifecycle_access_control_scenarios -- --ignored --nocapture
```

### Expected Behavior
- **Without credentials**: Services fail to start (expected)
- **With invalid credentials**: Services start but operations fail
- **With valid credentials + TEE registration**: Full flow succeeds

## Test Infrastructure

### ServiceManager
- Builds and starts both key-generation and key-retrieval services
- Applies environment configuration from test-specific `.env` files
- Manages service lifecycle with proper cleanup
- Provides health checking and timeout handling

### TEE Helpers (`tee_helpers` module)
- **`generate_mock_tee_address()`** - Creates test TEE addresses
- **`generate_invalid_address()`** - Creates addresses for negative testing
- **`create_tee_access_control_condition()`** - Builds Lit Protocol conditions
- **`get_tee_management_abi()`** - Provides complete contract ABI
- **`create_mock_auth_context()`** - Creates authentication context for retrieval

### Configuration Files

#### `.env.key-generation`
```env
# TEE Management contract configuration
ACCESS_CONTROL_CONTRACT_ADDRESS=0xfad92cd9af27e200a81102fa64a83c9e57104f3c
ACCESS_CONTROL_FUNCTION_NAME=isTeeActive
ACCESS_CONTROL_EXPECTED_VALUE=true
ACCESS_CONTROL_CHAIN=sepolia

# Lit Protocol settings
LIT_NETWORK=datil-dev
LIT_CHAIN=sepolia
```

#### `.env.key-retrieval`
```env
# PKP and Ethereum credentials (set for real testing)
# PKP_PUBLIC_KEY=0x...
# PKP_ETH_ADDRESS=0x...
# ETHEREUM_PRIVATE_KEY=0x...

# Lit Protocol settings
LIT_NETWORK=datil-dev
CHAIN=sepolia
```

## Security Features

### Access Control Validation
- Only addresses with active TEEs can decrypt keys
- Cryptographic proof via Intel TDX attestation
- Role-based access control (FullNode, ReplicaNode, Prover)
- Economic security through stake requirements

### Test Security
- Mock credentials for testing without real funds
- Isolated test environment with dedicated ports
- Proper service cleanup and error handling
- No sensitive data committed to repository

## Integration Points

### Lit Protocol
- BLS encryption with access control conditions
- Session signatures for decryption authorization
- PKP (Programmable Key Pairs) for TEE identity

### Intel TDX
- Hardware-based attestation for TEE validation
- Quote parsing and verification
- Runtime measurement validation

### Ethereum Integration
- Smart contract state verification
- On-chain TEE registry and lifecycle management
- Stake-based economic security model

## TEE Attestation with Lit Actions (NEW!)

### Overview
The `test_tee_attestation_with_lit_actions` test demonstrates **advanced multi-layer access control** using Lit Actions to verify TEE attestations before decrypting keys.

Based on: [LIT Protocol tee_secrets_test](https://github.com/LIT-Protocol/tee_secrets_test)

### Security Layers
1. **Code Identity**: Only specific Lit Action can decrypt (IPFS hash verification)
2. **Hardware Attestation**: TEE must provide valid attestation quote
3. **Contract State**: TEE must be active in TeeManagement contract

### Architecture
```
Rust Test → Lit Action (JS) → TEE /attest → Contract Verification → Decrypt
```

### Running the Test
```bash
# Set TEE endpoint
export TEE_URL=https://your-tee-instance.phala.network

# Run test
cargo test test_tee_attestation_with_lit_actions --package e2e-tests --lib -- --ignored --nocapture
```

### Implementation Status

✅ **Phase 1: Infrastructure** - Validated and working:
- Lit Action JavaScript loading from file system
- IPFS hash computation for code identity verification
- Multi-layer access control condition creation
- TEE endpoint configuration from environment variables
- Graceful fallback when dependencies unavailable

✅ **Phase 2: Lit Protocol Integration** - Fully functional:
- Connect to Lit Protocol DatilDev network
- Encrypt test data with unified access control conditions
- Create session signatures with dual abilities:
  - `AccessControlConditionDecryption` for secret access
  - `LitActionExecution` for running JavaScript in TEE
- Execute Lit Action with encrypted parameters
- Parse and validate execution responses
- Comprehensive error handling and logging

✅ **Phase 3: WASM Quote Verification** - Integrated and active:
- **Now using bundled Lit Action** (`tee_attestation_bundled.js`)
- Full dcap-qvl WASM library embedded inline (~1MB)
- Cryptographic Intel TDX quote verification
- PCCS collateral fetching from Phala Network
- Quote status validation (UpToDate check)
- Challenge binding verification in reportData
- Optional MR_ENCLAVE verification for approved TEE builds
- **No ES6 imports** - self-contained single file

### Current Test Behavior

**Active Lit Action**: `../../nebula-kms/lit-actions/tee_attestation_bundled.js` (822 lines, ~1MB)

> **Note**: Production Lit Actions are now in `nebula-kms/lit-actions/`. The e2e-tests reference implementations (basic, ES6, and WASM source) are preserved in git history.

**What Happens When You Run the Test**:

1. **Phase 1 Always Runs** (No credentials needed):
   - ✅ Loads bundled Lit Action with WASM library
   - ✅ Computes IPFS hash for code identity
   - ✅ Creates multi-layer access control conditions
   - ✅ Validates all infrastructure components

2. **Phase 2 Requires Credentials**:
   - Needs: `ETHEREUM_PRIVATE_KEY` environment variable
   - ✅ Connects to Lit Protocol network
   - ✅ Encrypts test secret with access conditions
   - ✅ Creates session signatures (10min expiry)
   - ✅ Executes bundled Lit Action

3. **Phase 3 Requires TEE Instance**:
   - Needs: `TEE_URL` environment variable pointing to Intel TDX TEE
   - Needs: Active TEE wallet in TeeManagement contract
   - ✅ **Full WASM verification executes inside Lit Action**:
     - Generates random challenge
     - Requests attestation from TEE
     - Verifies signature and challenge binding
     - **Fetches quote collateral from PCCS**
     - **Performs cryptographic quote validation**
     - **Checks quote status is "UpToDate"**
     - **Validates reportData contains challenge hash**
     - Decrypts secret only if all checks pass

### WASM Integration Details

**Problem Solved**: Original `tee_attestation_wasm.js` used ES6 `import` statements, which don't work in Lit Actions.

**Solution**: Created `tee_attestation_bundled.js` - a self-contained file that bundles the dcap-qvl WASM library inline.

**File Structure**:
- Lines 1-627: Inlined dcap_qvl_node.js WASM library
- Lines 628-822: Full TEE attestation verification logic
- No external dependencies or imports
- Functions `js_verify()` and `js_get_collateral()` available globally

**Bundling Approach**:
```javascript
// WASM library section (no exports)
function js_verify(raw_quote, quote_collateral, now) { ... }
function js_get_collateral(pccs_url, raw_quote) { ... }

// Verification logic section
const go = async () => {
  // Can call WASM functions directly
  const quoteCollateral = await js_get_collateral(pccs_url, quote);
  const result = js_verify(quote, quoteCollateral, now);
  // ... rest of verification
};
go();
```

### Lit Action Utilities
Now provided by `nebula_kms::lit` module:
- `load_lit_action_from_path(path)` - Load JavaScript from files
- `compute_ipfs_hash(code)` - IPFS CID for code identity
- `create_action_identity_condition(hash)` - Access control conditions
- `validate_lit_action_code(code)` - Code validation

### Production Lit Actions
Location: `crates/nebula-kms/lit-actions/`

**tee_attestation_bundled.js** (✅ **PRODUCTION** - Used by E2E test):
- **Self-contained with WASM library** (~1MB, 822 lines)
- Full cryptographic quote verification using dcap-qvl
- Intel TDX quote parsing and validation
- PCCS collateral fetching from Phala Network
- Quote status verification (UpToDate check)
- Challenge binding validation in reportData
- Optional MR_ENCLAVE verification
- **No ES6 imports** - completely standalone
- Challenge-response protocol with TEE `/attest` endpoint
- Signature verification and contract state checks
- Conditional decryption with multi-layer access control

See `crates/nebula-kms/lit-actions/README.md` for detailed documentation.

**Reference Implementations** (preserved in git history):
- Basic version without WASM (`tee_attestation.js`)
- ES6 source version (`tee_attestation_wasm.js`)
- WASM library source (`dcap_qvl_node.js`)

These development versions were consolidated into the production bundled version.

### Prerequisites by Phase

**Phase 1** (Infrastructure - Always runs):
- ✅ No external dependencies
- ✅ No credentials required
- ✅ Validates code loading, IPFS hashing, condition creation

**Phase 2** (Lit Protocol - Requires credentials):
- `ETHEREUM_PRIVATE_KEY` - Ethereum wallet for Lit Protocol authentication
- Optional: `PKP_ETH_ADDRESS` - Test wallet address (has default fallback)
- Network access to Lit Protocol DatilDev nodes

**Phase 3** (Full WASM Verification - Requires TEE):
- `TEE_URL` - Intel TDX TEE instance with `/attest` endpoint
  - Example: `https://your-tee.phala.network`
  - Must support challenge-response attestation
- Active TEE wallet in TeeManagement contract (Sepolia)
  - Contract: `0xfad92cd9af27e200a81102fa64a83c9e57104f3c`
  - TEE must be registered and activated
- Network access to PCCS server
  - Used: `https://pccs.phala.network/tdx/certification/v4`
  - For fetching quote collateral

## WASM Quote Verification Details

The bundled Lit Action (`tee_attestation_bundled.js`) implements full cryptographic verification using the inlined dcap-qvl WASM library:

### Verification Steps
1. **Challenge Generation**: Random 32-byte challenge for freshness
2. **TEE Attestation Request**: POST to `/attest` endpoint with challenge
3. **Signature Verification**: Verify TEE signed the challenge (prevents impersonation)
4. **Quote Collateral Fetch**: Retrieve certification chain from PCCS
5. **WASM Verification**: `js_verify()` validates quote cryptographically
6. **Status Check**: Ensure quote status is "UpToDate" (not expired/revoked)
7. **Challenge Binding**: Verify reportData contains challenge hash (prevents replay)
8. **Optional Build Check**: Verify MR_ENCLAVE matches approved TEE builds
9. **Decryption**: Only proceed if all checks pass

### WASM Library Functions

**`js_get_collateral(pccs_url, quote)`**:
- Fetches certification chain from PCCS
- Required for quote signature verification
- Returns collateral object with certificates

**`js_verify(quote, collateral, timestamp)`**:
- Parses Intel TDX quote structure
- Validates quote signature chain
- Checks certificate validity at timestamp
- Returns verification result with:
  - `status`: "UpToDate", "OutOfDate", "Revoked", etc.
  - `report.TD10`: TDX 1.0 report data
  - `report.TD10.report_data`: 64-byte report data (challenge binding)
  - `report.TD10.rt_mr3`: MR_ENCLAVE for build verification

### Security Properties

**Multi-layer Defense**:
- **Layer 1**: Code identity (IPFS hash of Lit Action)
- **Layer 2**: Hardware attestation (Intel TDX cryptographic proof)
- **Layer 3**: Contract state (on-chain TEE registry)

**Attack Prevention**:
- **Replay attacks**: Challenge binding in reportData
- **Impersonation**: Signature verification
- **Unauthorized builds**: Optional MR_ENCLAVE check
- **Expired quotes**: Timestamp-based validation

## Future Enhancements

### TEE Contract Testing
1. **Dynamic TEE Registration**: Tests that register TEEs during test execution
2. **Multi-Role Testing**: Validate different TEE roles have appropriate access
3. **Stake Management**: Test stake deposit, withdrawal, and slashing scenarios
4. **Delegate Functionality**: Test delegate wallet operations

### Performance & Load Testing
5. **Performance Testing**: Measure key generation and retrieval latencies
6. **Load Testing**: Multiple concurrent key operations
7. **Failure Recovery**: Test service restart and state recovery scenarios

### Advanced Integration
8. **Service Integration**: Connect key-generation and key-retrieval services with WASM verification
9. **MR_ENCLAVE Registry**: Maintain approved TEE build list in smart contract for build validation
10. **End-to-End Workflow**: Complete flow from key generation → encryption → webhook → retrieval with full attestation

### WASM Verification Enhancements
11. **Build Verification**: Enable and test MR_ENCLAVE checking for approved TEE builds
12. **Quote Expiry Testing**: Test behavior with expired or revoked quotes
13. **PCCS Fallback**: Support multiple PCCS endpoints for redundancy
14. **Quote Caching**: Cache collateral to reduce PCCS load