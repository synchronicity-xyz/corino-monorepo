// Contract configuration
// Update this with your deployed contract address
export const CONTRACT_ADDRESS = "0x92A698BE412dB1ac27b7FAC5df039579731b6579"

// DstackApp contract address (Base mainnet)
export const DSTACK_APP_ADDRESS = "0xb5D61aFDFeD750217231FEE9c3cEdDA33eA2db3d"

// TeeManagement ABI - relevant functions for dashboard
export const CONTRACT_ABI = [
  // Read teeCount
  {
    inputs: [],
    name: "teeCount",
    outputs: [{ name: "", type: "uint256" }],
    stateMutability: "view",
    type: "function"
  },
  // Read individual TEE by ID
  {
    inputs: [{ name: "id", type: "uint256" }],
    name: "tees",
    outputs: [
      { name: "teeWallet", type: "address" },
      { name: "teeDelegate", type: "address" },
      { name: "ipPort", type: "string" },
      { name: "pkX", type: "bytes32" },
      { name: "pkY", type: "bytes32" },
      { name: "deviceId", type: "bytes32" },
      { name: "role", type: "uint8" },
      { name: "stake", type: "uint256" },
      { name: "active", type: "bool" },
      { name: "hashCode", type: "bytes" },
      { name: "upgradeCounter", type: "uint256" },
      { name: "latestCode", type: "bool" },
      { name: "mrAggregated", type: "bytes32" },
      { name: "isUpgrading", type: "bool" }
    ],
    stateMutability: "view",
    type: "function"
  },
  // Read node status by role
  {
    inputs: [{ name: "role", type: "uint8" }],
    name: "nodesTypesStatus",
    outputs: [
      { name: "totalNodes", type: "uint256" },
      { name: "totalNodesWithLatestCode", type: "uint256" },
      { name: "threshold", type: "uint256" }
    ],
    stateMutability: "view",
    type: "function"
  },
  // Get active TEE addresses
  {
    inputs: [{ name: "", type: "uint256" }],
    name: "activeTeeAdd",
    outputs: [{ name: "", type: "address" }],
    stateMutability: "view",
    type: "function"
  },
  // Get stake amount by role
  {
    inputs: [{ name: "teeRole", type: "uint8" }],
    name: "stakeAmount",
    outputs: [{ name: "", type: "uint256" }],
    stateMutability: "view",
    type: "function"
  },
  // Check if TEE is allowed (for DstackApp integration)
  {
    inputs: [
      { name: "DeviceId", type: "bytes32" },
      { name: "Mraggregated", type: "bytes32" }
    ],
    name: "isAllowed",
    outputs: [{ name: "", type: "bool" }],
    stateMutability: "view",
    type: "function"
  },
  // Add hash (mrconfig) with role
  {
    inputs: [
      { name: "codeHash", type: "bytes" },
      { name: "role", type: "uint8" }
    ],
    name: "addHash",
    outputs: [],
    stateMutability: "nonpayable",
    type: "function"
  },
  // Set stake amount for a role
  {
    inputs: [
      { name: "teeRole", type: "uint8" },
      { name: "amount", type: "uint256" }
    ],
    name: "setStake",
    outputs: [],
    stateMutability: "nonpayable",
    type: "function"
  }
] as const

// DstackApp ABI - for compose hash management
export const DSTACK_APP_ABI = [
  {
    inputs: [{ name: "composeHash", type: "bytes32" }],
    name: "addComposeHash",
    outputs: [],
    stateMutability: "nonpayable",
    type: "function"
  },
  {
    inputs: [{ name: "composeHash", type: "bytes32" }],
    name: "allowedComposeHashes",
    outputs: [{ name: "", type: "bool" }],
    stateMutability: "view",
    type: "function"
  },
  {
    inputs: [],
    name: "owner",
    outputs: [{ name: "", type: "address" }],
    stateMutability: "view",
    type: "function"
  }
] as const

// Role enum mapping
export const ROLES: Record<number, string> = {
  0: "NONE",
  1: "FULLNODE",
  2: "REPLICANODE",
  3: "PROVER"
}

// Chain configuration - update for your target network
export const CHAIN_ID = 8453 // Base mainnet (use 84532 for Base Sepolia)
