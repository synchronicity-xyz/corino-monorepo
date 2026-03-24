# Corino Monorepo

Unified monorepo combining the Nebula KMS (Key Management System) and TeeManagement smart contracts.

## 📁 Project Structure

```
corino-monorepo/
├── contracts/              # Foundry smart contracts project
│   ├── src/               # Solidity contracts (TeeManagement, etc.)
│   ├── test/              # Contract tests
│   ├── script/            # Deployment scripts
│   └── foundry.toml       # Foundry configuration
├── services/              # Rust services workspace
│   ├── key-generation/    # Key generation service
│   ├── key-retrieval/     # Key retrieval service (TEE-based)
│   ├── nebula-kms/        # Shared KMS library
│   └── tests/             # Integration & E2E tests
├── dashboard/             # Frontend dashboard
├── docker/                # Docker configurations
├── Cargo.toml            # Rust workspace root
└── README.md
```

## 🚀 Quick Start

### Prerequisites

- **Rust**: 1.70+ (`rustup install stable`)
- **Foundry**: For smart contracts (`curl -L https://foundry.paradigm.xyz | bash`)
- **Node.js**: 18+ (for dashboard)
- **Docker**: For containerized deployment
- **Nebula Rollup**: Clone the nebula-rollup repository if you need rollup functionality
  - The key-generation service has path dependencies to nebula-rollup
  - Update paths in `services/key-generation/Cargo.toml` after cloning
  - Or use git dependencies instead of path dependencies

### Setup

1. **Clone and configure**:
```bash
cd corino-monorepo
cp .env.example .env
# Edit .env with your configuration
```

2. **Build Rust services**:
```bash
cargo build --release
```

3. **Build smart contracts**:
```bash
cd contracts
forge build
```

4. **Setup dashboard**:
```bash
cd dashboard
npm install
npm run dev
```

## 🔑 Services

### Key Generation Service
Generates and encrypts keys using Lit Protocol, stores metadata on Sovereign rollup.

```bash
cargo run --bin key-generation
```

### Key Retrieval Service
Decrypts keys using Lit Protocol + Dstack TEE for secure key access.

```bash
cargo run --bin key-retrieval
```

## 📜 Smart Contracts

### TeeManagement Contract
Manages TEE registration, validation, and forced inclusion keys.

**Deploy**:
```bash
cd contracts
forge script script/DeployTeeManagement_Base.s.sol:DeployTeeManagement_Base --rpc-url $RPC_URL --broadcast
```

**Test**:
```bash
forge test
```

## 🐳 Docker

Build and run all services:
```bash
docker-compose up -d
```

## 📊 Dashboard

Access the management dashboard at `http://localhost:3000` after running:
```bash
cd dashboard
npm run dev
```

## 🧪 Testing

**Rust tests**:
```bash
cargo test
```

**Contract tests**:
```bash
cd contracts
forge test
```

**Integration tests**:
```bash
cargo test --package integration-tests
```

## 🔧 Configuration

Key environment variables:

- `ROLLUP_URL`: Sovereign rollup RPC endpoint
- `LIT_NETWORK`: Lit Protocol network (cayenne/habanero)
- `DSTACK_TEE_URL`: Dstack TEE endpoint
- `ENABLE_ROLLUP_TRANSACTIONS`: Enable rollup submission
- `KEY_GENERATION_INTERVAL_MS`: Key generation frequency

See `.env.example` for complete configuration.

## 📖 Architecture

### Key Generation Flow
```
Timer → Generate Key → Encrypt (Lit) → Store → Broadcast → Rollup Submit
```

### Key Retrieval Flow
```
Request → Fetch from Rollup → Decrypt in TEE → Return Key
```

### Smart Contract Integration
- TEE registration and validation
- Forced inclusion key management
- On-chain key metadata storage

## 🤝 Contributing

1. Create a feature branch
2. Make your changes
3. Run tests: `cargo test && cd contracts && forge test`
4. Submit a pull request

## 📄 License

MIT OR Apache-2.0
