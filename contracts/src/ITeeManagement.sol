// SPDX-License-Identifier: MIT
pragma solidity ^0.8.22;

/**
 * @title ITeeManagement
 * @notice Interface for TeeManagement contract authorization
 */
interface ITeeManagement {
    /**
     * @notice Check if a TEE with given deviceId and mrAggregated is allowed
     * @param DeviceId The device ID of the TEE
     * @param Mraggregated The aggregated measurement hash
     * @return bool True if the TEE is active and authorized
     */
    function isAllowed(
        bytes32 DeviceId,
        bytes32 Mraggregated
    ) external view returns (bool);
}
