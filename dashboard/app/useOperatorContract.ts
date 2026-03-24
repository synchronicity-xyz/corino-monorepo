import { useState, useEffect, useCallback } from "react"
import { BrowserProvider, Contract, formatEther, parseEther } from "ethers"
import { CONTRACT_ADDRESS, CONTRACT_ABI, ROLES } from "./contract"

export type TeeStatus = "active" | "onboarded"

export interface OperatorTee {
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

export interface StakeAmounts {
  FULLNODE: string
  REPLICANODE: string
  PROVER: string
}

export function useOperatorContract(account: string | null) {
  const [myTees, setMyTees] = useState<OperatorTee[]>([])
  const [stakeAmounts, setStakeAmounts] = useState<StakeAmounts>({
    FULLNODE: "0",
    REPLICANODE: "0",
    PROVER: "0"
  })
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)

  // Fetch TEEs where connected wallet is the delegate
  const fetchMyTees = useCallback(async () => {
    if (!account || typeof window.ethereum === "undefined") {
      return
    }

    try {
      setLoading(true)
      setError(null)

      const provider = new BrowserProvider(window.ethereum)
      const contract = new Contract(CONTRACT_ADDRESS, CONTRACT_ABI, provider)

      // Get total TEE count
      const count = await contract.teeCount()
      const teeCount = Number(count)

      // Fetch all TEEs and filter by delegate
      const teesData: OperatorTee[] = []
      for (let i = 0; i < teeCount; i++) {
        const tee = await contract.tees(i)
        // Only include TEEs where connected wallet is the delegate
        if (tee.teeDelegate.toLowerCase() === account.toLowerCase()) {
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
      }
      setMyTees(teesData)

      // Fetch stake amounts for each role
      const fullnodeStake = await contract.stakeAmount(1)
      const replicaStake = await contract.stakeAmount(2)
      const proverStake = await contract.stakeAmount(3)
      
      setStakeAmounts({
        FULLNODE: formatEther(fullnodeStake),
        REPLICANODE: formatEther(replicaStake),
        PROVER: formatEther(proverStake)
      })

    } catch (err) {
      console.error("Error fetching TEEs:", err)
      setError(err instanceof Error ? err.message : "Failed to fetch TEEs")
    } finally {
      setLoading(false)
    }
  }, [account])

  // Fetch TEEs when account changes
  useEffect(() => {
    fetchMyTees()
  }, [fetchMyTees])

  // Onboard a new TEE
  const onboardTEE = useCallback(async (
    quote: string,
    role: number,
    ipPort: string,
    stakeAmount: string
  ) => {
    if (!account || typeof window.ethereum === "undefined") {
      throw new Error("Wallet not connected")
    }

    const provider = new BrowserProvider(window.ethereum)
    const signer = await provider.getSigner()
    const contract = new Contract(CONTRACT_ADDRESS, CONTRACT_ABI, signer)

    // Convert quote to bytes if it's a hex string
    const quoteBytes = quote.startsWith("0x") ? quote : `0x${quote}`
    
    const tx = await contract.onboardTEE(quoteBytes, role, ipPort, {
      value: parseEther(stakeAmount)
    })
    
    await tx.wait()
    await fetchMyTees() // Refresh list
    return tx.hash
  }, [account, fetchMyTees])

  // Withdraw stake (deStakeByDelegate)
  const deStake = useCallback(async (teeAddress: string) => {
    if (!account || typeof window.ethereum === "undefined") {
      throw new Error("Wallet not connected")
    }

    const provider = new BrowserProvider(window.ethereum)
    const signer = await provider.getSigner()
    const contract = new Contract(CONTRACT_ADDRESS, CONTRACT_ABI, signer)

    const tx = await contract.deStakeByDelegate(teeAddress)
    await tx.wait()
    await fetchMyTees()
    return tx.hash
  }, [account, fetchMyTees])

  // Request upgrade for a TEE
  const requestUpgrade = useCallback(async (teeAddress: string) => {
    if (!account || typeof window.ethereum === "undefined") {
      throw new Error("Wallet not connected")
    }

    const provider = new BrowserProvider(window.ethereum)
    const signer = await provider.getSigner()
    const contract = new Contract(CONTRACT_ADDRESS, CONTRACT_ABI, signer)

    const tx = await contract.requestTeeUpgrade(teeAddress)
    await tx.wait()
    await fetchMyTees()
    return tx.hash
  }, [account, fetchMyTees])

  // Deactivate a TEE
  const deactivate = useCallback(async (teeAddress: string) => {
    if (!account || typeof window.ethereum === "undefined") {
      throw new Error("Wallet not connected")
    }

    const provider = new BrowserProvider(window.ethereum)
    const signer = await provider.getSigner()
    const contract = new Contract(CONTRACT_ADDRESS, CONTRACT_ABI, signer)

    const tx = await contract.deactivateTee(teeAddress)
    await tx.wait()
    await fetchMyTees()
    return tx.hash
  }, [account, fetchMyTees])

  // Complete upgrade with new quote
  const completeUpgrade = useCallback(async (newQuote: string, teeWallet: string) => {
    if (!account || typeof window.ethereum === "undefined") {
      throw new Error("Wallet not connected")
    }

    const provider = new BrowserProvider(window.ethereum)
    const signer = await provider.getSigner()
    const contract = new Contract(CONTRACT_ADDRESS, CONTRACT_ABI, signer)

    const quoteBytes = newQuote.startsWith("0x") ? newQuote : `0x${newQuote}`
    
    const tx = await contract.teeUpgraded(quoteBytes, teeWallet)
    await tx.wait()
    await fetchMyTees()
    return tx.hash
  }, [account, fetchMyTees])

  return {
    myTees,
    stakeAmounts,
    loading,
    error,
    refetch: fetchMyTees,
    onboardTEE,
    deStake,
    requestUpgrade,
    deactivate,
    completeUpgrade
  }
}
