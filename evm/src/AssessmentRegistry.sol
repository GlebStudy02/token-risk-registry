// SPDX-License-Identifier: MIT
pragma solidity 0.8.39;

import {Ownable} from "@openzeppelin/contracts/access/Ownable.sol";
import {Ownable2Step} from "@openzeppelin/contracts/access/Ownable2Step.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";

/// @title AssessmentRegistry
/// @notice On-chain registry of token security assessment proofs.
/// @dev Implements spec/requirements.md (v15.11.2026) and decisions P-1..P-7:
///      - Ownable2Step with renounceOwnership disabled (P-1, B10)
///      - Pausable from OpenZeppelin (B9, P-6)
///      - Two-slot packed Assessment struct (P-2)
///      - Non-upgradeable, no proxy, no selfdestruct, no external calls, no ETH (P-7, B11, B14)
///      - O(1) operations with no loops over data (B12)
contract AssessmentRegistry is Ownable2Step, Pausable {
    /// @notice Risk level codes (section 2 of spec/requirements.md).
    enum RiskLevel {
        Undisclosed,      // 0 - не раскрывается (опубликован только хеш)
        Low,              // 1 - низкий
        Medium,           // 2 - средний
        High,             // 3 - высокий
        Critical,         // 4 - критический
        InsufficientData  // 5 - недостаточно данных
    }

    /// @notice Revocation reason codes (section 7 of spec/requirements.md).
    enum RevokeReason {
        None,                   // 0 - запись действует
        SourceDataError,        // 1 - ошибка исходных данных
        MethodologyError,       // 2 - ошибка методики
        PublisherKeyCompromise, // 3 - компрометация ключа издателя
        Other                   // 4 - иное
    }

    /// @notice Maximum valid RiskLevel code.
    uint8 public constant MAX_RISK_LEVEL = uint8(RiskLevel.InsufficientData);

    /// @notice Maximum valid RevokeReason code.
    uint8 public constant MAX_REVOKE_REASON = uint8(RevokeReason.Other);

    /// @notice Per-token summary packed into a single 256-bit storage slot.
    struct SubjectState {
        uint32 count;
        uint64 lastObservedBlock;
    }

    /// @notice Assessment record packed into exactly two 256-bit storage slots (P-2).
    ///         Slot 0: reportHash (256 bits)
    ///         Slot 1: publisher (160) + observedBlock (64) + methodVersion (16) + riskLevel (8) + revokeReason (8) = 256 bits
    struct Assessment {
        bytes32 reportHash;
        address publisher;
        uint64 observedBlock;
        uint16 methodVersion;
        uint8 riskLevel;
        uint8 revokeReason;
    }

    // -------------------------------------------------------------------------
    // Custom errors grouped by the 5 failure classes (spec/requirements.md, sec. 7)
    // -------------------------------------------------------------------------

    // Class 1: нет прав (Unauthorized)
    // Also inherited: OwnableUnauthorizedAccount(address account)
    error UnauthorizedPublisher(address caller);
    error UnauthorizedRevoker(address caller);

    // Class 2: пауза (Paused)
    // Inherited from Pausable: EnforcedPause()

    // Class 3: неверный вход (InvalidInput)
    // Also inherited: OwnableInvalidOwner(address owner)
    error InvalidChainId(uint256 expected, uint64 actual);
    error InvalidTokenAddress();
    error InvalidReportHash();
    error InvalidMethodVersion();
    error InvalidRiskLevel(uint8 riskLevel);
    error InvalidObservedBlock(uint64 observedBlock, uint256 currentBlock);
    error InvalidRevokeReason(uint8 reason);
    error InvalidPublisherAddress();

    // Class 4: конфликт состояния (StateConflict)
    error ConflictObservedBlockOrder(uint64 observedBlock, uint64 lastObservedBlock);
    error ConflictUnexpectedIndex(uint32 expectedIndex, uint32 currentCount);
    error ConflictCountOverflow();
    error ConflictAlreadyRevoked(uint32 index);
    error ConflictPublisherAlreadyActive(address publisher);
    error ConflictPublisherNotActive(address publisher);
    error ConflictAlreadyPaused();
    error ConflictNotPaused();
    error ConflictRenounceOwnershipDisabled();

    // Class 5: не найдено (NotFound)
    error NotFoundAssessment(uint64 chainId, address token, uint32 index);
    error NotFoundAnyAssessment(uint64 chainId, address token);

    // -------------------------------------------------------------------------
    // Events (spec/requirements.md, sec. 7)
    // Also inherited:
    //   OwnershipTransferred(address indexed previousOwner, address indexed newOwner)
    //   OwnershipTransferStarted(address indexed previousOwner, address indexed newOwner)
    //   Paused(address account)
    //   Unpaused(address account)
    // -------------------------------------------------------------------------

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

    event AssessmentRevoked(
        uint64 chainId,
        address indexed token,
        uint32 indexed index,
        uint8 reason,
        address indexed revoker
    );

    event PublisherAdded(address indexed publisher);
    event PublisherRemoved(address indexed publisher);

    // -------------------------------------------------------------------------
    // Storage
    // -------------------------------------------------------------------------

    mapping(address => bool) private _publishers;
    mapping(bytes32 => SubjectState) private _subjects;
    mapping(bytes32 => mapping(uint32 => Assessment)) private _assessments;

    // -------------------------------------------------------------------------
    // O1: Initialization
    // -------------------------------------------------------------------------

    /// @notice Initializes the registry with the given administrator (O1).
    /// @dev Reverts with OwnableInvalidOwner (InvalidInput) if initialAdmin is zero.
    ///      Emits OwnershipTransferred(address(0), initialAdmin).
    constructor(address initialAdmin) Ownable(initialAdmin) {}

    // -------------------------------------------------------------------------
    // O2: Publish assessment
    // -------------------------------------------------------------------------

    /// @notice Publishes a new token security assessment (O2).
    /// @dev Preconditions are checked strictly in the order of section 7 of spec/requirements.md.
    function publish(
        uint64 chainId,
        address token,
        uint32 expectedIndex,
        bytes32 reportHash,
        uint8 riskLevel,
        uint16 methodVersion,
        uint64 observedBlock
    ) external whenNotPaused {
        if (!_publishers[msg.sender]) {
            revert UnauthorizedPublisher(msg.sender);
        }
        if (uint256(chainId) != block.chainid) {
            revert InvalidChainId(block.chainid, chainId);
        }
        if (token == address(0)) {
            revert InvalidTokenAddress();
        }
        if (reportHash == bytes32(0)) {
            revert InvalidReportHash();
        }
        if (methodVersion == 0) {
            revert InvalidMethodVersion();
        }
        if (riskLevel > MAX_RISK_LEVEL) {
            revert InvalidRiskLevel(riskLevel);
        }
        if (uint256(observedBlock) > block.number) {
            revert InvalidObservedBlock(observedBlock, block.number);
        }

        bytes32 key = subjectKey(chainId, token);
        SubjectState memory subject = _subjects[key];

        if (observedBlock < subject.lastObservedBlock) {
            revert ConflictObservedBlockOrder(observedBlock, subject.lastObservedBlock);
        }
        if (expectedIndex != subject.count) {
            revert ConflictUnexpectedIndex(expectedIndex, subject.count);
        }
        if (subject.count == type(uint32).max) {
            revert ConflictCountOverflow();
        }

        _assessments[key][expectedIndex] = Assessment({
            reportHash: reportHash,
            publisher: msg.sender,
            observedBlock: observedBlock,
            methodVersion: methodVersion,
            riskLevel: riskLevel,
            revokeReason: 0
        });

        _subjects[key] = SubjectState({
            count: expectedIndex + 1,
            lastObservedBlock: observedBlock
        });

        emit AssessmentPublished(
            chainId,
            token,
            expectedIndex,
            reportHash,
            riskLevel,
            methodVersion,
            observedBlock,
            msg.sender
        );
    }

    // -------------------------------------------------------------------------
    // O3: Revoke assessment
    // -------------------------------------------------------------------------

    /// @notice Revokes an existing assessment with a non-empty reason code (O3).
    /// @dev Preconditions are checked strictly in the order of section 7 of spec/requirements.md.
    function revoke(uint64 chainId, address token, uint32 index, uint8 reason) external {
        if (reason == 0 || reason > MAX_REVOKE_REASON) {
            revert InvalidRevokeReason(reason);
        }
        if (uint256(chainId) != block.chainid) {
            revert InvalidChainId(block.chainid, chainId);
        }
        if (token == address(0)) {
            revert InvalidTokenAddress();
        }

        bytes32 key = subjectKey(chainId, token);
        if (index >= _subjects[key].count) {
            revert NotFoundAssessment(chainId, token, index);
        }

        Assessment storage assessment = _assessments[key][index];

        bool isAdmin = msg.sender == owner();
        if (!isAdmin) {
            if (!(_publishers[msg.sender] && assessment.publisher == msg.sender)) {
                revert UnauthorizedRevoker(msg.sender);
            }
            if (paused()) {
                revert EnforcedPause();
            }
        }

        if (assessment.revokeReason != 0) {
            revert ConflictAlreadyRevoked(index);
        }

        assessment.revokeReason = reason;

        emit AssessmentRevoked(chainId, token, index, reason, msg.sender);
    }

    // -------------------------------------------------------------------------
    // O4 & O5: Publisher management
    // -------------------------------------------------------------------------

    /// @notice Adds an authorized publisher (O4).
    function addPublisher(address publisher) external onlyOwner {
        if (publisher == address(0)) {
            revert InvalidPublisherAddress();
        }
        if (_publishers[publisher]) {
            revert ConflictPublisherAlreadyActive(publisher);
        }
        _publishers[publisher] = true;
        emit PublisherAdded(publisher);
    }

    /// @notice Removes an authorized publisher without revoking their existing records (O5).
    function removePublisher(address publisher) external onlyOwner {
        if (!_publishers[publisher]) {
            revert ConflictPublisherNotActive(publisher);
        }
        _publishers[publisher] = false;
        emit PublisherRemoved(publisher);
    }

    // -------------------------------------------------------------------------
    // O6 & O7: Pause management
    // -------------------------------------------------------------------------

    /// @notice Pauses publishing and publisher-initiated revocations (O6).
    function pause() external onlyOwner {
        if (paused()) {
            revert ConflictAlreadyPaused();
        }
        _pause();
    }

    /// @notice Unpauses the registry (O7).
    function unpause() external onlyOwner {
        if (!paused()) {
            revert ConflictNotPaused();
        }
        _unpause();
    }

    // -------------------------------------------------------------------------
    // O8 & O9: Ownership transfer (inherited from Ownable2Step) + disabled renounce
    // -------------------------------------------------------------------------

    /// @notice Disabled to satisfy B10 (admin cannot renounce ownership without a successor).
    function renounceOwnership() public pure override {
        revert ConflictRenounceOwnershipDisabled();
    }

    // -------------------------------------------------------------------------
    // O10: Read operations (work when paused, O(1))
    // -------------------------------------------------------------------------

    /// @notice Computes the subject key used to index token history (NF3).
    function subjectKey(uint64 chainId, address token) public pure returns (bytes32) {
        return keccak256(abi.encode(chainId, token));
    }

    /// @notice Returns whether an address is currently an active publisher.
    function isPublisher(address account) external view returns (bool) {
        return _publishers[account];
    }

    /// @notice Returns the number of assessments published for a token.
    function getAssessmentCount(uint64 chainId, address token) external view returns (uint32) {
        return _subjects[subjectKey(chainId, token)].count;
    }

    /// @notice Returns the count and last observed block for a token.
    function getSubjectState(
        uint64 chainId,
        address token
    ) external view returns (uint32 count, uint64 lastObservedBlock) {
        SubjectState memory state = _subjects[subjectKey(chainId, token)];
        return (state.count, state.lastObservedBlock);
    }

    /// @notice Returns an assessment by index; reverts NotFoundAssessment if index >= count.
    function getAssessment(
        uint64 chainId,
        address token,
        uint32 index
    ) external view returns (Assessment memory) {
        bytes32 key = subjectKey(chainId, token);
        if (index >= _subjects[key].count) {
            revert NotFoundAssessment(chainId, token, index);
        }
        return _assessments[key][index];
    }

    /// @notice Returns the latest assessment and its index (P-3: even if revoked).
    ///         Reverts NotFoundAnyAssessment if no assessments exist for the token.
    function getLatestAssessment(
        uint64 chainId,
        address token
    ) external view returns (uint32 index, Assessment memory assessment) {
        bytes32 key = subjectKey(chainId, token);
        uint32 count = _subjects[key].count;
        if (count == 0) {
            revert NotFoundAnyAssessment(chainId, token);
        }
        index = count - 1;
        assessment = _assessments[key][index];
    }

    /// @notice Verifies whether the supplied hash matches the stored assessment and returns revocation status (F6, NF2).
    function verifyAssessment(
        uint64 chainId,
        address token,
        uint32 index,
        bytes32 expectedHash
    ) external view returns (bool hashMatches, bool isRevoked, uint8 revokeReason) {
        bytes32 key = subjectKey(chainId, token);
        if (index >= _subjects[key].count) {
            revert NotFoundAssessment(chainId, token, index);
        }
        Assessment storage assessment = _assessments[key][index];
        hashMatches = assessment.reportHash == expectedHash;
        revokeReason = assessment.revokeReason;
        isRevoked = revokeReason != 0;
    }
}
