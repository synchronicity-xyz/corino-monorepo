"use client"

import { useState } from "react"
import { BrowserProvider } from "ethers"
import Link from "next/link"
import { useOperatorContract, type OperatorTee } from "../useOperatorContract"

export default function OperatorPage() {
  const [account, setAccount] = useState<string | null>(null)
  const [isConnecting, setIsConnecting] = useState(false)
  
  // Onboarding form state
  const [teeEndpoint, setTeeEndpoint] = useState("")
  const [quote, setQuote] = useState("")
  const [selectedRole, setSelectedRole] = useState<number>(1)
  const [ipPort, setIpPort] = useState("")
  const [customStake, setCustomStake] = useState("")
  const [fetchingQuote, setFetchingQuote] = useState(false)
  const [onboarding, setOnboarding] = useState(false)
  
  // Action states
  const [actionLoading, setActionLoading] = useState<string | null>(null)
  const [upgradeQuote, setUpgradeQuote] = useState<{ [key: string]: string }>({})
  
  // Contract hook
  const {
    myTees,
    stakeAmounts,
    loading,
    error,
    refetch,
    onboardTEE,
    deStake,
    requestUpgrade,
    deactivate,
    completeUpgrade
  } = useOperatorContract(account)

  const connectWallet = async () => {
    if (typeof window.ethereum === "undefined") {
      alert("Please install MetaMask or another Web3 wallet!")
      return
    }

    try {
      setIsConnecting(true)
      const provider = new BrowserProvider(window.ethereum)
      const accounts = await provider.send("eth_requestAccounts", [])
      setAccount(accounts[0])
    } catch (error) {
      console.error("Error connecting wallet:", error)
      alert("Failed to connect wallet")
    } finally {
      setIsConnecting(false)
    }
  }

  const disconnectWallet = () => {
    setAccount(null)
  }

  const formatAddress = (address: string) => {
    return `${address.slice(0, 6)}...${address.slice(-4)}`
  }

  // Fetch quote from TEE endpoint via proxy (avoids CORS)
  const fetchQuote = async () => {
    if (!teeEndpoint) {
      alert("Please enter a TEE endpoint")
      return
    }

    try {
      setFetchingQuote(true)
      const response = await fetch("/api/fetch-quote", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ endpoint: teeEndpoint })
      })
      const data = await response.json()
      if (!response.ok) {
        throw new Error(data.error || "Failed to fetch quote")
      }
      setQuote(data.quote)
    } catch (err) {
      console.error("Error fetching quote:", err)
      alert(err instanceof Error ? err.message : "Failed to fetch quote from TEE endpoint")
    } finally {
      setFetchingQuote(false)
    }
  }

  // Handle onboarding
  const handleOnboard = async () => {
    if (!quote || !ipPort) {
      alert("Please fill in all fields")
      return
    }

    const roleKey = selectedRole === 1 ? "FULLNODE" : selectedRole === 2 ? "REPLICANODE" : "PROVER"
    const requiredStake = stakeAmounts[roleKey as keyof typeof stakeAmounts]
    const stakeToSend = customStake || (parseFloat(requiredStake) + 0.001).toString() // Add a bit extra for fees

    try {
      setOnboarding(true)
      await onboardTEE(quote, selectedRole, ipPort, stakeToSend)
      alert("TEE onboarded successfully!")
      // Reset form
      setQuote("")
      setTeeEndpoint("")
      setIpPort("")
      setCustomStake("")
    } catch (err: unknown) {
      console.error("Error onboarding:", err)
      const errorMessage = err instanceof Error ? err.message : "Unknown error"
      alert(`Failed to onboard TEE: ${errorMessage}`)
    } finally {
      setOnboarding(false)
    }
  }

  // Action handlers
  const handleDeStake = async (tee: OperatorTee) => {
    if (tee.active) {
      alert("TEE must be deactivated before withdrawing stake")
      return
    }
    try {
      setActionLoading(`destake-${tee.id}`)
      await deStake(tee.teeWallet)
      alert("Stake withdrawn successfully!")
    } catch (err: unknown) {
      const errorMessage = err instanceof Error ? err.message : "Unknown error"
      alert(`Failed to withdraw stake: ${errorMessage}`)
    } finally {
      setActionLoading(null)
    }
  }

  const handleRequestUpgrade = async (tee: OperatorTee) => {
    try {
      setActionLoading(`upgrade-${tee.id}`)
      await requestUpgrade(tee.teeWallet)
      alert("Upgrade requested! TEE is now in upgrading state.")
    } catch (err: unknown) {
      const errorMessage = err instanceof Error ? err.message : "Unknown error"
      alert(`Failed to request upgrade: ${errorMessage}`)
    } finally {
      setActionLoading(null)
    }
  }

  const handleDeactivate = async (tee: OperatorTee) => {
    if (!tee.active) {
      alert("TEE is already deactivated")
      return
    }
    try {
      setActionLoading(`deactivate-${tee.id}`)
      await deactivate(tee.teeWallet)
      alert("TEE deactivated successfully!")
    } catch (err: unknown) {
      const errorMessage = err instanceof Error ? err.message : "Unknown error"
      alert(`Failed to deactivate: ${errorMessage}`)
    } finally {
      setActionLoading(null)
    }
  }

  const handleCompleteUpgrade = async (tee: OperatorTee) => {
    const newQuote = upgradeQuote[tee.id]
    if (!newQuote) {
      alert("Please enter the new quote")
      return
    }
    try {
      setActionLoading(`complete-${tee.id}`)
      await completeUpgrade(newQuote, tee.teeWallet)
      alert("Upgrade completed successfully!")
      setUpgradeQuote(prev => ({ ...prev, [tee.id]: "" }))
    } catch (err: unknown) {
      const errorMessage = err instanceof Error ? err.message : "Unknown error"
      alert(`Failed to complete upgrade: ${errorMessage}`)
    } finally {
      setActionLoading(null)
    }
  }

  return (
    <div className="min-h-screen bg-gray-50">
      {/* Navigation */}
      <nav className="h-14 border-b bg-white">
        <div className="mx-auto flex h-full max-w-6xl items-center justify-between px-4">
          <div className="flex items-center gap-6">
            <span className="font-semibold">TEE OPERATOR</span>
            <Link href="/" className="text-sm text-gray-600 hover:text-gray-900">
              Admin Dashboard →
            </Link>
          </div>
          <div className="flex gap-4 items-center text-sm">
            {account ? (
              <div className="flex items-center gap-2">
                <span className="px-3 py-1 text-xs font-medium bg-green-100 text-green-800 rounded-full">
                  {formatAddress(account)}
                </span>
                <button
                  onClick={disconnectWallet}
                  className="px-3 py-1 text-xs font-medium bg-red-100 text-red-800 rounded hover:bg-red-200"
                >
                  Disconnect
                </button>
              </div>
            ) : (
              <button
                onClick={connectWallet}
                disabled={isConnecting}
                className="px-4 py-1.5 text-sm font-medium bg-blue-600 text-white rounded hover:bg-blue-700 disabled:bg-gray-400"
              >
                {isConnecting ? "Connecting..." : "Connect Wallet"}
              </button>
            )}
          </div>
        </div>
      </nav>

      <main className="mx-auto max-w-6xl px-4 py-8 space-y-8">
        {/* Onboarding Section */}
        <section className="bg-white rounded-lg border p-6 shadow-sm">
          <h2 className="text-lg font-semibold mb-4">Onboard New TEE</h2>
          
          {!account ? (
            <p className="text-gray-500">Connect your wallet to onboard a TEE</p>
          ) : (
            <div className="space-y-4">
              {/* Step 1: Fetch Quote */}
              <div className="border-b pb-4">
                <h3 className="text-sm font-medium text-gray-700 mb-2">Step 1: Fetch Quote from TEE</h3>
                <div className="flex gap-2">
                  <input
                    type="text"
                    placeholder="TEE Endpoint (e.g., http://localhost:8080)"
                    value={teeEndpoint}
                    onChange={(e) => setTeeEndpoint(e.target.value)}
                    className="flex-1 px-3 py-2 border rounded text-sm"
                  />
                  <button
                    onClick={fetchQuote}
                    disabled={fetchingQuote || !teeEndpoint}
                    className="px-4 py-2 bg-gray-800 text-white text-sm rounded hover:bg-gray-700 disabled:bg-gray-400"
                  >
                    {fetchingQuote ? "Fetching..." : "Fetch Quote"}
                  </button>
                </div>
              </div>

              {/* Step 2: Configure & Submit */}
              <div>
                <h3 className="text-sm font-medium text-gray-700 mb-2">Step 2: Configure & Submit</h3>
                <div className="grid grid-cols-2 gap-4">
                  <div>
                    <label className="block text-xs text-gray-500 mb-1">Quote (hex)</label>
                    <textarea
                      placeholder="0x..."
                      value={quote}
                      onChange={(e) => setQuote(e.target.value)}
                      className="w-full px-3 py-2 border rounded text-sm font-mono h-24"
                    />
                  </div>
                  <div className="space-y-3">
                    <div>
                      <label className="block text-xs text-gray-500 mb-1">Role</label>
                      <select
                        value={selectedRole}
                        onChange={(e) => setSelectedRole(Number(e.target.value))}
                        className="w-full px-3 py-2 border rounded text-sm"
                      >
                        <option value={1}>FULLNODE (Stake: {stakeAmounts.FULLNODE} ETH)</option>
                        <option value={2}>REPLICANODE (Stake: {stakeAmounts.REPLICANODE} ETH)</option>
                        <option value={3}>PROVER (Stake: {stakeAmounts.PROVER} ETH)</option>
                      </select>
                    </div>
                    <div>
                      <label className="block text-xs text-gray-500 mb-1">TEE IP:Port</label>
                      <input
                        type="text"
                        placeholder="192.168.1.1:8080"
                        value={ipPort}
                        onChange={(e) => setIpPort(e.target.value)}
                        className="w-full px-3 py-2 border rounded text-sm"
                      />
                    </div>
                    <div>
                      <label className="block text-xs text-gray-500 mb-1">Stake Amount (ETH, optional - will use role default + fee)</label>
                      <input
                        type="text"
                        placeholder="Auto-calculated"
                        value={customStake}
                        onChange={(e) => setCustomStake(e.target.value)}
                        className="w-full px-3 py-2 border rounded text-sm"
                      />
                    </div>
                  </div>
                </div>
                <button
                  onClick={handleOnboard}
                  disabled={onboarding || !quote || !ipPort}
                  className="mt-4 px-6 py-2 bg-blue-600 text-white text-sm font-medium rounded hover:bg-blue-700 disabled:bg-gray-400"
                >
                  {onboarding ? "Onboarding..." : "Onboard TEE"}
                </button>
              </div>
            </div>
          )}
        </section>

        {/* My TEEs Section */}
        <section className="bg-white rounded-lg border p-6 shadow-sm">
          <div className="flex items-center justify-between mb-4">
            <h2 className="text-lg font-semibold">My TEEs</h2>
            <button
              onClick={refetch}
              disabled={loading}
              className="px-3 py-1 text-xs font-medium bg-gray-100 text-gray-700 rounded hover:bg-gray-200"
            >
              {loading ? "Loading..." : "Refresh"}
            </button>
          </div>

          {!account ? (
            <p className="text-gray-500">Connect your wallet to see your TEEs</p>
          ) : error ? (
            <div className="bg-red-50 border border-red-200 rounded p-3">
              <p className="text-red-800 text-sm">{error}</p>
            </div>
          ) : myTees.length === 0 ? (
            <p className="text-gray-500">No TEEs found for this wallet</p>
          ) : (
            <div className="space-y-4">
              {myTees.map((tee) => (
                <div key={tee.id} className="border rounded-lg p-4">
                  <div className="flex items-start justify-between">
                    <div className="space-y-2">
                      {/* Status badges */}
                      <div className="flex gap-2">
                        <span className={`px-2 py-1 text-xs font-semibold rounded ${
                          tee.active ? "bg-green-100 text-green-800" : "bg-gray-100 text-gray-800"
                        }`}>
                          {tee.active ? "ACTIVE" : "INACTIVE"}
                        </span>
                        <span className={`px-2 py-1 text-xs font-medium rounded ${
                          tee.latestCode ? "bg-blue-100 text-blue-800" : "bg-orange-100 text-orange-800"
                        }`}>
                          {tee.latestCode ? "Latest Code" : "Update Needed"}
                        </span>
                        {tee.isUpgrading && (
                          <span className="px-2 py-1 text-xs font-medium rounded bg-yellow-100 text-yellow-800">
                            UPGRADING
                          </span>
                        )}
                      </div>
                      
                      {/* TEE Info */}
                      <div className="grid grid-cols-2 gap-x-8 gap-y-1 text-sm">
                        <div>
                          <span className="text-gray-500">TEE Wallet:</span>
                          <span className="ml-2 font-mono">{formatAddress(tee.teeWallet)}</span>
                        </div>
                        <div>
                          <span className="text-gray-500">Role:</span>
                          <span className="ml-2 font-medium">{tee.role}</span>
                        </div>
                        <div>
                          <span className="text-gray-500">Stake:</span>
                          <span className="ml-2">{tee.stake} ETH</span>
                        </div>
                        <div>
                          <span className="text-gray-500">Endpoint:</span>
                          <span className="ml-2">{tee.ipPort || "N/A"}</span>
                        </div>
                      </div>
                    </div>

                    {/* Actions */}
                    <div className="flex flex-col gap-2">
                      {tee.active && (
                        <button
                          onClick={() => handleDeactivate(tee)}
                          disabled={actionLoading === `deactivate-${tee.id}`}
                          className="px-3 py-1 text-xs font-medium bg-orange-100 text-orange-800 rounded hover:bg-orange-200 disabled:opacity-50"
                        >
                          {actionLoading === `deactivate-${tee.id}` ? "..." : "Deactivate"}
                        </button>
                      )}
                      
                      {!tee.latestCode && !tee.isUpgrading && (
                        <button
                          onClick={() => handleRequestUpgrade(tee)}
                          disabled={actionLoading === `upgrade-${tee.id}`}
                          className="px-3 py-1 text-xs font-medium bg-blue-100 text-blue-800 rounded hover:bg-blue-200 disabled:opacity-50"
                        >
                          {actionLoading === `upgrade-${tee.id}` ? "..." : "Request Upgrade"}
                        </button>
                      )}
                      
                      {!tee.active && parseFloat(tee.stake) > 0 && (
                        <button
                          onClick={() => handleDeStake(tee)}
                          disabled={actionLoading === `destake-${tee.id}`}
                          className="px-3 py-1 text-xs font-medium bg-red-100 text-red-800 rounded hover:bg-red-200 disabled:opacity-50"
                        >
                          {actionLoading === `destake-${tee.id}` ? "..." : "Withdraw Stake"}
                        </button>
                      )}
                    </div>
                  </div>

                  {/* Upgrade completion form */}
                  {tee.isUpgrading && (
                    <div className="mt-4 pt-4 border-t">
                      <p className="text-sm text-yellow-700 mb-2">
                        TEE is upgrading. Submit the new quote to complete:
                      </p>
                      <div className="flex gap-2">
                        <input
                          type="text"
                          placeholder="New quote (0x...)"
                          value={upgradeQuote[tee.id] || ""}
                          onChange={(e) => setUpgradeQuote(prev => ({ ...prev, [tee.id]: e.target.value }))}
                          className="flex-1 px-3 py-2 border rounded text-sm font-mono"
                        />
                        <button
                          onClick={() => handleCompleteUpgrade(tee)}
                          disabled={actionLoading === `complete-${tee.id}` || !upgradeQuote[tee.id]}
                          className="px-4 py-2 bg-green-600 text-white text-sm rounded hover:bg-green-700 disabled:bg-gray-400"
                        >
                          {actionLoading === `complete-${tee.id}` ? "..." : "Complete Upgrade"}
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </section>
      </main>
    </div>
  )
}
