// SPDX-License-Identifier: MIT
pragma solidity 0.8.39;

/// @notice Minimal decoy contract emitting AssessmentPublished with the exact same signature
///         from a different address, used to test platform decoder origin filtering.
contract DecoyEmitter {
    event AssessmentPublished(
        uint64 chainId,
        address indexed token,
        uint32 indexed index,
        bytes32 reportHash,
        uint8 riskLevel,
        uint16 methodVersion,
        uint64 observedBlock,
        address indexed publisher
    );

    function emitFake(
        uint64 chainId,
        address token,
        uint32 index,
        bytes32 reportHash,
        uint8 riskLevel,
        uint16 methodVersion,
        uint64 observedBlock,
        address publisher
    ) external {
        emit AssessmentPublished(
            chainId,
            token,
            index,
            reportHash,
            riskLevel,
            methodVersion,
            observedBlock,
            publisher
        );
    }
}
