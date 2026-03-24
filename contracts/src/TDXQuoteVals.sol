// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;

import "@openzeppelin/contracts-upgradeable/access/OwnableUpgradeable.sol";

abstract contract TDXQuoteVals is OwnableUpgradeable {
    uint256 public userDataOffset;
    uint256 public userDataLen;

    uint256 public mrtdOffset;
    uint256 public mrtdLen;

    uint256 public rtmr0Offset;
    uint256 public rtmr0Len;

    uint256 public rtmr1Offset;
    uint256 public rtmr1Len;

    uint256 public rtmr2Offset;
    uint256 public rtmr2Len;

    uint256 public rtmr3Offset;
    uint256 public rtmr3Len;

    uint256 public reportDataOffset;
    uint256 public reportDataLen;

    uint256 public rdAddressOffset;
    uint256 public rdAddressLen;

    uint256 public mrconfigOffset;
    uint256 public mrconfigLen;

    uint256 public mrownerOffset;
    uint256 public mrownerLen;

    uint256 public mrownerconfigOffset;
    uint256 public mrownerconfigLen;

    uint256 public pkOffset;
    uint256 public pkLen;

    uint256 public tdattOffset;
    uint256 public tdattLen;

    uint256 public xfamOffset;
    uint256 public xfamLen;

    uint256 public teeTcbSvnOffset;
    uint256 public teeTcbSvnLen;

    // No constructor needed - TeeManagement will handle Ownable initialization

    function setMrtdVals(uint256 offset, uint256 len) external onlyOwner {
        mrtdOffset = offset;
        mrtdLen = len;
    }

    function setUserDataVals(uint256 offset, uint256 len) external onlyOwner {
        userDataOffset = offset;
        userDataLen = len;
    }

    function setRtmr0Vals(uint256 offset, uint256 len) external onlyOwner {
        rtmr0Offset = offset;
        rtmr0Len = len;
    }

    function setRtmr1Vals(uint256 offset, uint256 len) external onlyOwner {
        rtmr1Offset = offset;
        rtmr1Len = len;
    }

    function setRtmr2Vals(uint256 offset, uint256 len) external onlyOwner {
        rtmr2Offset = offset;
        rtmr2Len = len;
    }

    function setRtmr3Vals(uint256 offset, uint256 len) external onlyOwner {
        rtmr3Offset = offset;
        rtmr3Len = len;
    }

    function setReportDataVals(uint256 offset, uint256 len) external onlyOwner {
        reportDataOffset = offset;
        reportDataLen = len;
    }

    function setRdAddressVals(uint256 offset, uint256 len) external onlyOwner {
        rdAddressOffset = offset;
        rdAddressLen = len;
    }

    function setMrconfigVals(uint256 offset, uint256 len) external onlyOwner {
        mrconfigOffset = offset;
        mrconfigLen = len;
    }

    function setMrownerVals(uint256 offset, uint256 len) external onlyOwner {
        mrownerLen = offset;
        mrownerOffset = len;
    }

    function setMrownerconfigVals(
        uint256 offset,
        uint256 len
    ) external onlyOwner {
        mrownerconfigOffset = offset;
        mrownerconfigLen = len;
    }

    function setPkVals(uint256 offset, uint256 len) external onlyOwner {
        pkOffset = offset;
        pkLen = len;
    }

    function setTdAtt(uint256 offset, uint256 len) external onlyOwner {
        tdattOffset = offset;
        tdattLen = len;
    }

    function setXfam(uint256 offset, uint256 len) external onlyOwner {
        xfamOffset = offset;
        xfamLen = len;
    }

    function setTeeTcbSvn(uint256 offset, uint256 len) external onlyOwner {
        teeTcbSvnOffset = offset;
        teeTcbSvnLen = len;
    }

    uint256[50] private __gap;
}
