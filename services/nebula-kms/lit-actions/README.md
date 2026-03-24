# Lit Actions for Nebula KMS

This directory contains production Lit Action JavaScript code used by Nebula KMS services.

## Available Lit Actions

### tee_attestation_bundled.js

Production-ready TEE attestation verification with bundled WASM quote verification.

**Features:**
- Challenge-response protocol for replay attack prevention
- Signature verification of TEE attestation responses
- Full cryptographic quote verification using bundled dcap-qvl WASM library
- PCCS collateral fetching for Intel TDX quotes
- Quote status validation (UpToDate check)
- Challenge binding verification in reportData
- Optional MR_ENCLAVE verification for specific builds

**Usage:**

```rust
use nebula_kms::lit::load_lit_action_from_path;

// Load the Lit Action code
let code = load_lit_action_from_path("path/to/nebula-kms/lit-actions/tee_attestation_bundled.js")?;

// Compute IPFS hash for access control
let ipfs_hash = nebula_kms::lit::compute_ipfs_hash(&code)?;

// Use in Lit Protocol encryption with access control conditions
```

**Parameters when executing:**
- `ciphertext`: The encrypted data to decrypt
- `dataToEncryptHash`: Hash of the original data
- `accessControlConditions`: JSON array of access control conditions
- `teeUrl`: URL of the TEE instance (with `/attest` endpoint)
- `mrEnclave` (optional): Expected MR_ENCLAVE value for build verification

**Security Model:**

Multi-layer defense:
1. **Code Identity**: Only this specific Lit Action (by IPFS hash) can decrypt
2. **Hardware Attestation**: TEE must provide valid Intel TDX quote
3. **Cryptographic Verification**: WASM library validates quote signatures
4. **Contract State**: TEE must be active in on-chain registry
5. **Challenge-Response**: Prevents replay attacks
6. **Quote Freshness**: Timestamp-based validation

**File Size:** ~822 lines (~1MB with embedded WASM)

**Dependencies:** None (fully self-contained, WASM bundled inline)

## Development Notes

### Testing Lit Actions Locally

```bash
# From e2e-tests directory
cargo test test_tee_attestation_with_lit_actions -- --ignored --nocapture
```

### Updating Lit Actions

1. Make changes to the JavaScript file
2. Test thoroughly with E2E tests
3. Compute new IPFS hash: `nebula_kms::lit::compute_ipfs_hash(&code)`
4. Update access control conditions with new hash if needed
5. Run full test suite to verify compatibility

### Reference Implementations

See `crates/tests/e2e-tests/lit-actions/` for:
- `tee_attestation.js` - Basic version without WASM verification
- `tee_attestation_wasm.js` - ES6 version with imports (reference only)
- `dcap_qvl_node.js` - Source WASM library (used for bundling)

## Production Deployment

Services should load Lit Actions from this directory at runtime:

```rust
use std::path::PathBuf;
use nebula_kms::lit::load_lit_action_from_path;

// In production, use absolute path or relative to binary location
let lit_actions_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    .join("../nebula-kms/lit-actions");

let tee_action = load_lit_action_from_path(
    lit_actions_dir.join("tee_attestation_bundled.js")
)?;
```

## Version History

- **v1.0** (Current): Bundled WASM verification, production-ready
  - Full Intel TDX quote verification
  - PCCS collateral fetching
  - Challenge binding in reportData
  - Quote status validation
