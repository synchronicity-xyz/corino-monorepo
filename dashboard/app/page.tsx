"use client"

import { useState } from "react"
import { BrowserProvider } from "ethers"
import Link from "next/link"
import { useTeeContract, type TeeStatus } from "./useTeeContract"
import { useAdminContract } from "./useAdminContract"
import { ROLES } from "./contract"

export default function Page() {
  const [account, setAccount] = useState<string | null>(null)
  const [isConnecting, setIsConnecting] = useState(false)
  const [selectedStatus, setSelectedStatus] = useState<TeeStatus | "all">("all")
  
  // Admin form states
  const [composeHash, setComposeHash] = useState("")
  const [mrConfig, setMrConfig] = useState("")
  const [selectedRole, setSelectedRole] = useState(1) // FULLNODE
  const [stakeAmount, setStakeAmount] = useState("")
  const [txStatus, setTxStatus] = useState<{ type: "success" | "error", message: string } | null>(null)
  
  // Fetch TEEs from smart contract
  const { tees, nodeStats, loading, error, refetch } = useTeeContract(account)
  const { addComposeHash, addMrConfig, loading: adminLoading } = useAdminContract()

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

  const filteredTees = selectedStatus === "all" 
    ? tees 
    : tees.filter(tee => tee.status === selectedStatus)

  const handleAddComposeHash = async () => {
    try {
      setTxStatus(null)
      const txHash = await addComposeHash(composeHash)
      setTxStatus({ type: "success", message: `Compose hash added! TX: ${txHash}` })
      setComposeHash("")
    } catch (err) {
      setTxStatus({ type: "error", message: err instanceof Error ? err.message : "Failed to add compose hash" })
    }
  }

  const handleAddMrConfig = async () => {
    try {
      setTxStatus(null)
      const txHash = await addMrConfig(mrConfig, selectedRole, stakeAmount)
      setTxStatus({ type: "success", message: `MrConfig added! TX: ${txHash}` })
      setMrConfig("")
      setStakeAmount("")
    } catch (err) {
      setTxStatus({ type: "error", message: err instanceof Error ? err.message : "Failed to add MrConfig" })
    }
  }

  return (
    <div className="space-y-8">

      {/* Top Bar Example */}
      <nav className="h-14 border-b bg-white">
        <div className="mx-auto flex h-full max-w-6xl items-center justify-between px-4">
          <div className="flex items-center gap-6">
            <span className="font-semibold">ADMIN DASHBOARD</span>
            <Link href="/operator" className="text-sm text-gray-600 hover:text-gray-900">
              TEE Operator →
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
                className="px-4 py-1.5 text-sm font-medium bg-blue-600 text-white rounded hover:bg-blue-700 disabled:bg-gray-400 disabled:cursor-not-allowed"
              >
                {isConnecting ? "Connecting..." : "Connect Wallet"}
              </button>
            )}
          </div>
        </div>
      </nav>

      {/* Admin Actions Section */}
      {account && (
        <section className="mx-auto max-w-6xl px-4">
          <h2 className="text-lg font-semibold mb-4">Admin Actions</h2>
          
          {/* Transaction Status */}
          {txStatus && (
            <div className={`mb-4 p-3 rounded-lg text-sm ${
              txStatus.type === "success" 
                ? "bg-green-50 text-green-800 border border-green-200" 
                : "bg-red-50 text-red-800 border border-red-200"
            }`}>
              {txStatus.message}
            </div>
          )}

          <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
            {/* Add Compose Hash */}
            <div className="rounded-lg border bg-white p-5 shadow-sm">
              <h3 className="text-sm font-semibold text-gray-700 mb-3">Add Compose Hash (DstackApp)</h3>
              <div className="space-y-3">
                <input
                  type="text"
                  value={composeHash}
                  onChange={(e) => setComposeHash(e.target.value)}
                  placeholder="0x... (32 bytes / 64 hex chars)"
                  className="w-full px-3 py-2 text-sm border rounded-lg focus:outline-none focus:ring-2 focus:ring-blue-500 font-mono"
                />
                <button
                  onClick={handleAddComposeHash}
                  disabled={adminLoading || !composeHash}
                  className="w-full px-4 py-2 text-sm font-medium bg-blue-600 text-white rounded-lg hover:bg-blue-700 disabled:bg-gray-400 disabled:cursor-not-allowed"
                >
                  {adminLoading ? "Processing..." : "Add Compose Hash"}
                </button>
              </div>
            </div>

            {/* Add MrConfig with Role and Stake */}
            <div className="rounded-lg border bg-white p-5 shadow-sm">
              <h3 className="text-sm font-semibold text-gray-700 mb-3">Add MrConfig (TeeManagement)</h3>
              <div className="space-y-3">
                <input
                  type="text"
                  value={mrConfig}
                  onChange={(e) => setMrConfig(e.target.value)}
                  placeholder="0x... (48 bytes / 96 hex chars)"
                  className="w-full px-3 py-2 text-sm border rounded-lg focus:outline-none focus:ring-2 focus:ring-blue-500 font-mono"
                />
                <div className="flex gap-3">
                  <select
                    value={selectedRole}
                    onChange={(e) => setSelectedRole(Number(e.target.value))}
                    className="flex-1 px-3 py-2 text-sm border rounded-lg focus:outline-none focus:ring-2 focus:ring-blue-500"
                  >
                    <option value={1}>{ROLES[1]}</option>
                    <option value={2}>{ROLES[2]}</option>
                    <option value={3}>{ROLES[3]}</option>
                  </select>
                  <input
                    type="text"
                    value={stakeAmount}
                    onChange={(e) => setStakeAmount(e.target.value)}
                    placeholder="Stake (ETH)"
                    className="flex-1 px-3 py-2 text-sm border rounded-lg focus:outline-none focus:ring-2 focus:ring-blue-500"
                  />
                </div>
                <button
                  onClick={handleAddMrConfig}
                  disabled={adminLoading || !mrConfig}
                  className="w-full px-4 py-2 text-sm font-medium bg-purple-600 text-white rounded-lg hover:bg-purple-700 disabled:bg-gray-400 disabled:cursor-not-allowed"
                >
                  {adminLoading ? "Processing..." : "Add MrConfig"}
                </button>
              </div>
            </div>
          </div>
        </section>
      )}

      {/* Tag Filters and TEE Cards */}
      <section className="mx-auto max-w-6xl px-4 space-y-6">
        {/* Tag/Button Filters */}
        <div className="flex gap-3">
          <button
            onClick={() => setSelectedStatus("all")}
            className={`px-4 py-2 rounded-full text-sm font-medium transition-colors ${
              selectedStatus === "all"
                ? "bg-blue-600 text-white"
                : "bg-gray-100 text-gray-700 hover:bg-gray-200"
            }`}
          >
            All Tees
          </button>
          <button
            onClick={() => setSelectedStatus("active")}
            className={`px-4 py-2 rounded-full text-sm font-medium transition-colors ${
              selectedStatus === "active"
                ? "bg-green-600 text-white"
                : "bg-gray-100 text-gray-700 hover:bg-gray-200"
            }`}
          >
            Active Tees
          </button>
          <button
            onClick={() => setSelectedStatus("onboarded")}
            className={`px-4 py-2 rounded-full text-sm font-medium transition-colors ${
              selectedStatus === "onboarded"
                ? "bg-purple-600 text-white"
                : "bg-gray-100 text-gray-700 hover:bg-gray-200"
            }`}
          >
            Onboarded Tees
          </button>
        </div>

        {/* Loading State */}
        {loading && (
          <div className="text-center py-8">
            <p className="text-gray-500">Loading TEEs...</p>
          </div>
        )}

        {/* Error State */}
        {error && (
          <div className="bg-red-50 border border-red-200 rounded-lg p-4">
            <p className="text-red-800 text-sm">
              <strong>Error:</strong> {error}
            </p>
            <button
              onClick={refetch}
              className="mt-2 px-3 py-1 text-xs font-medium bg-red-100 text-red-800 rounded hover:bg-red-200"
            >
              Retry
            </button>
          </div>
        )}

        {/* TEE Cards Stack */}
        {!loading && !error && (
          <div className="flex flex-col gap-4">
          {filteredTees.map((tee) => (
            <div
              key={tee.id}
              className="rounded-lg border bg-white p-5 shadow-sm hover:shadow-md transition-shadow"
            >
              <div className="flex items-center gap-4">
                {/* Status Badge */}
                <div className="flex-1">
                  <span
                    className={`px-3 py-1 text-xs font-semibold rounded-full whitespace-nowrap ${
                      tee.status === "active"
                        ? "bg-green-100 text-green-800"
                        : "bg-purple-100 text-purple-800"
                    }`}
                  >
                    {tee.status.toUpperCase()}
                  </span>
                </div>

                {/* TEE Wallet */}
                <div className="flex-1">
                  <p className="text-xs text-gray-500">TEE Wallet</p>
                  <p className="text-xs font-mono font-medium text-gray-900">
                    {tee.teeWallet}
                  </p>
                </div>

                {/* Code Status */}
                <div className="flex-1">
                  <p className="text-xs text-gray-500">Code Status</p>
                  <span
                    className={`inline-block px-2 py-1 text-xs font-medium rounded ${
                      tee.latestCode
                        ? "bg-blue-100 text-blue-800"
                        : "bg-orange-100 text-orange-800"
                    }`}
                  >
                    {tee.latestCode ? "Up to date" : "Update needed"}
                  </span>
                </div>

                {/* Role */}
                <div className="flex-1">
                  <p className="text-xs text-gray-500">Role</p>
                  <p className="text-sm font-medium text-gray-900">{tee.role}</p>
                </div>

                {/* Stake */}
                <div className="flex-1">
                  <p className="text-xs text-gray-500">Stake</p>
                  <p className="text-sm font-medium text-gray-900">{tee.stake} ETH</p>
                </div>

                {/* IP/Port */}
                <div className="flex-1">
                  <p className="text-xs text-gray-500">Endpoint</p>
                  <p className="text-sm font-medium text-gray-900 truncate">
                    {tee.ipPort || "N/A"}
                  </p>
                </div>

                {/* Action Buttons */}
                <div className="flex flex-col gap-1.5">
                  <button className="px-3 py-1 text-xs font-bold bg-green-100 text-green-800 rounded hover:bg-green-200 transition-colors">
                    Activate
                  </button>
                  <button className="px-3 py-1 text-xs font-bold bg-red-100 text-red-800 rounded hover:bg-red-200 transition-colors">
                    Reject
                  </button>
                  <button className="px-3 py-1 text-xs font-bold bg-orange-100 text-orange-800 rounded hover:bg-orange-200 transition-colors">
                    Deactivate
                  </button>
                  <button className="px-3 py-1 text-xs font-bold bg-yellow-100 text-yellow-800 rounded hover:bg-yellow-200 transition-colors">
                    Slash
                  </button>
                </div>
              </div>
            </div>
          ))}
          </div>
        )}

        {/* Empty State */}
        {!loading && !error && filteredTees.length === 0 && (
          <div className="text-center py-12">
            <p className="text-gray-500">No TEEs found for this filter.</p>
          </div>
        )}
      </section>

    </div>
  );
}

