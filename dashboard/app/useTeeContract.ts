import { useState, useEffect, useCallback } from "react"
import { BrowserProvider, Contract, formatEther } from "ethers"
import { CONTRACT_ADDRESS, CONTRACT_ABI, ROLES } from "./contract"

export type TeeStatus = "active" | "onboarded"

export interface Tee {
  id: string
  teeWallet: string
  teeDelegate: string
  ipPort: string
  deviceId: string
  role: string
  roleId: number
  stake: string
  active: boolean
  latestCode: boolean
  isUpgrading: boolean
  status: TeeStatus
}

export interface NodeStats {
  role: string
  totalNodes: number
  totalNodesWithLatestCode: number
  threshold: number
}

export function useTeeContract(account: string | null) {
  const [tees, setTees] = useState<Tee[]>([])
  const [nodeStats, setNodeStats] = useState<NodeStats[]>([])
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const fetchTees = useCallback(async () => {
    if (!account || typeof window.ethereum === "undefined") {
      return
    }

    try {
      setLoading(true)
      setError(null)

      const provider = new BrowserProvider(window.ethereum)
      const contract = new Contract(CONTRACT_ADDRESS, CONTRACT_ABI, provider)

      // checker
      const network = await provider.getNetwork()
      console.log("Connected network:", network)

      // checker
      const code = await provider.getCode(CONTRACT_ADDRESS)
      console.log("Contract bytecode:", code)

      // Get total TEE count
      const count = await contract.teeCount()
      const teeCount = Number(count)

      // Fetch all TEEs
      const teesData: Tee[] = []
      for (let i = 0; i < teeCount; i++) {
        const tee = await contract.tees(i)
        teesData.push({
          id: i.toString(),
          teeWallet: tee.teeWallet,
          teeDelegate: tee.teeDelegate,
          ipPort: tee.ipPort,
          deviceId: tee.deviceId,
          role: ROLES[Number(tee.role)] || "Unknown",
          roleId: Number(tee.role),
          stake: formatEther(tee.stake),
          active: tee.active,
          latestCode: tee.latestCode,
          isUpgrading: tee.isUpgrading,
          status: tee.active ? "active" : "onboarded"
        })
      }
      setTees(teesData)

      // Fetch node stats for each role (1=FULLNODE, 2=REPLICANODE, 3=PROVER)
      const stats: NodeStats[] = []
      for (let role = 1; role <= 3; role++) {
        const status = await contract.nodesTypesStatus(role)
        stats.push({
          role: ROLES[role],
          totalNodes: Number(status.totalNodes),
          totalNodesWithLatestCode: Number(status.totalNodesWithLatestCode),
          threshold: Number(status.threshold)
        })
      }
      setNodeStats(stats)

    } catch (err) {
      console.error("Error fetching TEEs:", err)
      setError(err instanceof Error ? err.message : "Failed to fetch TEEs")
    } finally {
      setLoading(false)
    }
  }, [account])

  // Fetch TEEs when account changes
  useEffect(() => {
    fetchTees()
  }, [fetchTees])

  // Function to manually refresh data
  const refetch = useCallback(() => {
    fetchTees()
  }, [fetchTees])

  return { tees, nodeStats, loading, error, refetch }
}
