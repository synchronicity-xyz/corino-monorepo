import { useState, useCallback } from "react"
import { BrowserProvider, Contract, parseEther } from "ethers"
import { 
  CONTRACT_ADDRESS, 
  CONTRACT_ABI, 
  DSTACK_APP_ADDRESS, 
  DSTACK_APP_ABI 
} from "./contract"

export function useAdminContract() {
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const addComposeHash = useCallback(async (composeHash: string) => {
    if (typeof window.ethereum === "undefined") {
      throw new Error("Please install MetaMask")
    }

    try {
      setLoading(true)
      setError(null)

      // Validate and format hash
      let formattedHash = composeHash.trim()
      if (!formattedHash.startsWith("0x")) {
        formattedHash = "0x" + formattedHash
      }
      if (formattedHash.length !== 66) {
        throw new Error("Compose hash must be 32 bytes (64 hex characters)")
      }

      const provider = new BrowserProvider(window.ethereum)
      const signer = await provider.getSigner()
      const contract = new Contract(DSTACK_APP_ADDRESS, DSTACK_APP_ABI, signer)

      const tx = await contract.addComposeHash(formattedHash)
      await tx.wait()

      return tx.hash
    } catch (err) {
      const message = err instanceof Error ? err.message : "Transaction failed"
      setError(message)
      throw err
    } finally {
      setLoading(false)
    }
  }, [])

  const addMrConfig = useCallback(async (
    mrConfig: string, 
    role: number, 
    stake: string
  ) => {
    if (typeof window.ethereum === "undefined") {
      throw new Error("Please install MetaMask")
    }

    try {
      setLoading(true)
      setError(null)

      // Validate and format mrConfig (48 bytes = 96 hex chars)
      let formattedHash = mrConfig.trim()
      if (!formattedHash.startsWith("0x")) {
        formattedHash = "0x" + formattedHash
      }
      if (formattedHash.length !== 98) { // 0x + 96 chars
        throw new Error("MrConfig must be 48 bytes (96 hex characters)")
      }

      const provider = new BrowserProvider(window.ethereum)
      const signer = await provider.getSigner()
      const contract = new Contract(CONTRACT_ADDRESS, CONTRACT_ABI, signer)

      // First set the stake for this role if provided
      if (stake && parseFloat(stake) > 0) {
        const stakeTx = await contract.setStake(role, parseEther(stake))
        await stakeTx.wait()
      }

      // Then add the hash with role
      const tx = await contract.addHash(formattedHash, role)
      await tx.wait()

      return tx.hash
    } catch (err) {
      const message = err instanceof Error ? err.message : "Transaction failed"
      setError(message)
      throw err
    } finally {
      setLoading(false)
    }
  }, [])

  return { addComposeHash, addMrConfig, loading, error }
}
