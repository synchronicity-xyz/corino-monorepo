// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;

interface IAutomataDcapAttestationFee {
    function verifyAndAttestOnChain(
        bytes calldata rawQuote
    ) external payable returns (bool success, bytes memory output);

    function getBp() external view returns (uint16);
}
