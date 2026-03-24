// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;

library TDXQuoteLib {
    function slice(
        bytes memory data,
        uint256 start,
        uint256 length
    ) internal pure returns (bytes memory) {
        require(data.length >= start + length, "Slice out of bounds");

        bytes memory result = new bytes(length);
        for (uint256 i = 0; i < length; i++) {
            result[i] = data[i + start];
        }
        return result;
    }

    // parse ASCII hex string and return as address
    function hexStringToAddress(
        string memory s
    ) internal pure returns (address) {
        bytes memory raw = hexStringToBytes(s);
        return bytesToAddress(raw);
    }

    //Decode an ASCII hex string into raw bytes
    // Full hex string, optionally starting with "0x"
    function hexStringToBytes(
        string memory s
    ) internal pure returns (bytes memory) {
        bytes memory sb = bytes(s);
        uint256 offset = 0;
        if (sb.length >= 2 && sb[0] == "0" && sb[1] == "x") {
            offset = 2;
        }
        uint256 len = sb.length - offset;
        require(len % 2 == 0, "Hex string length must be even");
        bytes memory out = new bytes(len / 2);
        for (uint256 i = 0; i < out.length; i++) {
            uint8 hi = fromHexChar(uint8(sb[offset + 2 * i]));
            uint8 lo = fromHexChar(uint8(sb[offset + 2 * i + 1]));
            out[i] = bytes1((hi << 4) | lo);
        }
        return out;
    }

    //Cast the first 20 bytes of `b` into an EVM address
    //must be at least 20 bytes long
    function bytesToAddress(
        bytes memory b
    ) internal pure returns (address addr) {
        require(b.length >= 20, "Data too short for address");
        assembly {
            // load first 32 bytes, drop lower 12 bytes (= 96 bits)
            addr := div(mload(add(b, 32)), 0x1000000000000000000000000)
        }
    }

    function fromHexChar(uint8 c) internal pure returns (uint8) {
        if (c >= 0x30 && c <= 0x39) {
            return c - 0x30; // '0'–'9' → 0–9
        }
        if (c >= 0x61 && c <= 0x66) {
            return 10 + (c - 0x61); // 'a'–'f' → 10–15
        }
        if (c >= 0x41 && c <= 0x46) {
            return 10 + (c - 0x41); // 'A'–'F'
        }
        revert("Invalid hex char");
    }

    function extractEnclavePublicKey(
        bytes calldata quote,
        uint256 offset
    ) internal pure returns (bytes32 pubKeyX, bytes32 pubKeyY) {
        // Copy to memory so we can mload it
        bytes memory q = quote;
        assembly {
            // load 32 bytes starting at q + 32 + offset => pubKeyX
            pubKeyX := mload(add(q, add(32, offset)))
            // load next 32 bytes at q + 32 + offset + 32 => pubKeyY
            pubKeyY := mload(add(q, add(64, offset)))
        }
    }
}
