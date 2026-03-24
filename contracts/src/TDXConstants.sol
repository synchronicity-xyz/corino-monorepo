// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;

struct TDXVariable {
    uint256 offset;
    uint256 length;
}

contract TDXConstants {
    uint256 constant userDataOffset = 28;
    uint256 constant userDataLen = 20;

    uint256 constant mrtdOffset = 184;
    uint256 constant mrtdLen = 48;

    uint256 constant rtmr0Offset = 376;
    uint256 constant rtmr0Len = 48;

    uint256 rtmr1Offset = 424;
    uint256 rtmr1Len = 48;

    uint256 rtmr2Offset = 472;
    uint256 rtmr2Len = 48;

    uint256 rtmr3Offset = 520;
    uint256 rtmr3Len = 48;

    uint256 reportDataOffset = 568;
    uint256 reportDataLen = 64;

    uint256 rdAddressOffset = 568;
    uint256 rdAddressLen = 42;

    uint256 mrconfigOffset = 232;
    uint256 mrconfigLen = 48;

    uint256 pkOffset = 700;
    uint256 pkLen = 64;

    uint256 tdattOffset = 328;
    uint256 tdattLen = 8;

    uint256 xfamOffset = 336;
    uint256 xfamLen = 8;

    uint256 teeTcbSvnOffset = 344;
    uint256 teeTcbSvnLen = 16;
}
