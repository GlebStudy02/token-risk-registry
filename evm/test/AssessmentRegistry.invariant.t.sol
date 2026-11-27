// SPDX-License-Identifier: MIT
pragma solidity 0.8.39;

import {Test, Vm} from "forge-std/Test.sol";
import {StdInvariant} from "forge-std/StdInvariant.sol";
import {AssessmentRegistry} from "../src/AssessmentRegistry.sol";

/// @notice Stateful handler driving random sequences of O2-O9 + renounce + ETH forcing,
///         maintaining an independent operation model (I3-I8) and event-replayed model (I9).
contract RegistryHandler is Test {
    AssessmentRegistry public immutable registry;
    uint64 public immutable chainId;

    address[] public actors;
    address[] public tokens;

    bytes32 private constant TOPIC_OWNERSHIP_TRANSFERRED =
        keccak256("OwnershipTransferred(address,address)");
    bytes32 private constant TOPIC_OWNERSHIP_TRANSFER_STARTED =
        keccak256("OwnershipTransferStarted(address,address)");
    bytes32 private constant TOPIC_PAUSED = keccak256("Paused(address)");
    bytes32 private constant TOPIC_UNPAUSED = keccak256("Unpaused(address)");
    bytes32 private constant TOPIC_PUBLISHER_ADDED = keccak256("PublisherAdded(address)");
    bytes32 private constant TOPIC_PUBLISHER_REMOVED = keccak256("PublisherRemoved(address)");
    bytes32 private constant TOPIC_ASSESSMENT_PUBLISHED =
        keccak256("AssessmentPublished(uint64,address,uint32,bytes32,uint8,uint16,uint64,address)");
    bytes32 private constant TOPIC_ASSESSMENT_REVOKED =
        keccak256("AssessmentRevoked(uint64,address,uint32,uint8,address)");

    struct ShadowRecord {
        bytes32 reportHash;
        address publisher;
        uint64 observedBlock;
        uint64 publishedAtBlock;
        uint16 methodVersion;
        uint8 riskLevel;
        uint8 revokeReason;
        bool wasActivePublisherAtPublish;
    }

    struct EventRecord {
        bytes32 reportHash;
        address publisher;
        uint64 observedBlock;
        uint16 methodVersion;
        uint8 riskLevel;
        uint8 revokeReason;
    }

    bool public violatedI1;
    bool public violatedI4;
    bool public violatedI6;
    bool public violatedI7;
    bool public violatedI8;
    bool public violatedI9UnknownEvent;

    address public ghostOwner;
    address public ghostPendingOwner;
    bool public ghostPaused;
    mapping(address => bool) public ghostPublishers;
    mapping(address => uint32) public ghostCount;
    mapping(address => mapping(uint32 => ShadowRecord)) public ghostRecords;

    address public evtOwner;
    address public evtPendingOwner;
    bool public evtPaused;
    mapping(address => bool) public evtPublishers;
    mapping(address => uint32) public evtCount;
    mapping(address => uint64) public evtLastObserved;
    mapping(address => mapping(uint32 => EventRecord)) public evtRecords;

    uint256 public totalPublished;
    uint256 public totalRevoked;

    constructor(AssessmentRegistry _registry, address initialAdmin, Vm.Log[] memory deployLogs) {
        registry = _registry;
        chainId = uint64(block.chainid);

        actors.push(initialAdmin);
        actors.push(makeAddr("actor1"));
        actors.push(makeAddr("actor2"));
        actors.push(makeAddr("actor3"));
        actors.push(makeAddr("actor4"));

        tokens.push(makeAddr("token0"));
        tokens.push(makeAddr("token1"));
        tokens.push(makeAddr("token2"));

        ghostOwner = initialAdmin;
        _replayLogs(deployLogs);
    }

    function actorCount() external view returns (uint256) {
        return actors.length;
    }

    function tokenCount() external view returns (uint256) {
        return tokens.length;
    }

    function _replayLogs(Vm.Log[] memory logs) internal {
        for (uint256 i = 0; i < logs.length; i++) {
            if (logs[i].emitter != address(registry)) continue;
            bytes32 t0 = logs[i].topics[0];
            if (t0 == TOPIC_OWNERSHIP_TRANSFERRED) {
                address newOwner = address(uint160(uint256(logs[i].topics[2])));
                evtOwner = newOwner;
                evtPendingOwner = address(0);
            } else if (t0 == TOPIC_OWNERSHIP_TRANSFER_STARTED) {
                address newPending = address(uint160(uint256(logs[i].topics[2])));
                evtPendingOwner = newPending;
            } else if (t0 == TOPIC_PAUSED) {
                evtPaused = true;
            } else if (t0 == TOPIC_UNPAUSED) {
                evtPaused = false;
            } else if (t0 == TOPIC_PUBLISHER_ADDED) {
                address pub = address(uint160(uint256(logs[i].topics[1])));
                evtPublishers[pub] = true;
            } else if (t0 == TOPIC_PUBLISHER_REMOVED) {
                address pub = address(uint160(uint256(logs[i].topics[1])));
                evtPublishers[pub] = false;
            } else if (t0 == TOPIC_ASSESSMENT_PUBLISHED) {
                address token = address(uint160(uint256(logs[i].topics[1])));
                uint32 idx = uint32(uint256(logs[i].topics[2]));
                address pub = address(uint160(uint256(logs[i].topics[3])));
                (, bytes32 reportHash, uint8 riskLevel, uint16 methodVersion, uint64 observedBlock) =
                    abi.decode(logs[i].data, (uint64, bytes32, uint8, uint16, uint64));
                evtRecords[token][idx] = EventRecord({
                    reportHash: reportHash,
                    publisher: pub,
                    observedBlock: observedBlock,
                    methodVersion: methodVersion,
                    riskLevel: riskLevel,
                    revokeReason: 0
                });
                evtCount[token] = idx + 1;
                evtLastObserved[token] = observedBlock;
            } else if (t0 == TOPIC_ASSESSMENT_REVOKED) {
                address token = address(uint160(uint256(logs[i].topics[1])));
                uint32 idx = uint32(uint256(logs[i].topics[2]));
                (, uint8 reason) = abi.decode(logs[i].data, (uint64, uint8));
                evtRecords[token][idx].revokeReason = reason;
            } else {
                violatedI9UnknownEvent = true;
            }
        }
    }

    function actAdvanceBlock(uint8 delta) external {
        uint256 step = bound(delta, 1, 20);
        vm.roll(block.number + step);
    }

    function actForceEth(uint64 weiAmount) external {
        uint256 addAmount = bound(weiAmount, 1, 1 ether);
        vm.deal(address(registry), address(registry).balance + addAmount);
    }

    function actAddPublisher(uint8 callerSeed, uint8 pubSeed) external {
        address caller = callerSeed % 3 == 0 ? ghostOwner : actors[callerSeed % actors.length];
        address pub = pubSeed == 255 ? address(0) : actors[pubSeed % actors.length];

        vm.recordLogs();
        vm.prank(caller);
        try registry.addPublisher(pub) {
            ghostPublishers[pub] = true;
            _replayLogs(vm.getRecordedLogs());
        } catch {
            vm.getRecordedLogs();
        }
    }

    function actRemovePublisher(uint8 callerSeed, uint8 pubSeed) external {
        address caller = callerSeed % 3 == 0 ? ghostOwner : actors[callerSeed % actors.length];
        address pub = actors[pubSeed % actors.length];

        vm.recordLogs();
        vm.prank(caller);
        try registry.removePublisher(pub) {
            ghostPublishers[pub] = false;
            _replayLogs(vm.getRecordedLogs());
        } catch {
            vm.getRecordedLogs();
        }
    }

    function actPause(uint8 callerSeed) external {
        address caller = callerSeed % 2 == 0 ? ghostOwner : actors[callerSeed % actors.length];

        vm.recordLogs();
        vm.prank(caller);
        try registry.pause() {
            ghostPaused = true;
            _replayLogs(vm.getRecordedLogs());
        } catch {
            vm.getRecordedLogs();
        }
    }

    function actUnpause(uint8 callerSeed) external {
        address caller = callerSeed % 2 == 0 ? ghostOwner : actors[callerSeed % actors.length];

        vm.recordLogs();
        vm.prank(caller);
        try registry.unpause() {
            ghostPaused = false;
            _replayLogs(vm.getRecordedLogs());
        } catch {
            vm.getRecordedLogs();
        }
    }

    function actTransferOwnership(uint8 callerSeed, uint8 targetSeed) external {
        address caller = callerSeed % 2 == 0 ? ghostOwner : actors[callerSeed % actors.length];
        address target = targetSeed % 5 == 0 ? address(0) : actors[targetSeed % actors.length];

        vm.recordLogs();
        vm.prank(caller);
        try registry.transferOwnership(target) {
            ghostPendingOwner = target;
            _replayLogs(vm.getRecordedLogs());
        } catch {
            vm.getRecordedLogs();
        }
    }

    function actAcceptOwnership(uint8 callerSeed) external {
        address caller = (callerSeed % 2 == 0 && ghostPendingOwner != address(0))
            ? ghostPendingOwner
            : actors[callerSeed % actors.length];
        address expectedPending = ghostPendingOwner;

        vm.recordLogs();
        vm.prank(caller);
        try registry.acceptOwnership() {
            if (caller != expectedPending || expectedPending == address(0)) {
                violatedI8 = true;
            }
            ghostOwner = caller;
            ghostPendingOwner = address(0);
            _replayLogs(vm.getRecordedLogs());
        } catch {
            vm.getRecordedLogs();
        }
    }

    function actRenounceOwnership(uint8 callerSeed) external {
        address caller = callerSeed % 2 == 0 ? ghostOwner : actors[callerSeed % actors.length];
        vm.recordLogs();
        vm.prank(caller);
        try registry.renounceOwnership() {
            violatedI8 = true;
            _replayLogs(vm.getRecordedLogs());
        } catch {
            vm.getRecordedLogs();
        }
    }

    function actPublish(
        uint8 callerSeed,
        uint8 tokenSeed,
        bytes32 hashSeed,
        uint8 levelSeed,
        uint16 methodVersionSeed,
        uint8 obsMode,
        uint8 indexMode
    ) external {
        address caller = actors[callerSeed % actors.length];
        address token = tokens[tokenSeed % tokens.length];

        uint32 countBefore = registry.getAssessmentCount(chainId, token);
        (, uint64 lastObs) = registry.getSubjectState(chainId, token);
        bool pausedBefore = registry.paused();

        uint32 expectedIdx = indexMode % 5 == 0 ? countBefore + 1 : countBefore;
        bytes32 reportHash = hashSeed == bytes32(0) ? keccak256(abi.encodePacked(totalPublished, block.number)) : hashSeed;
        uint8 riskLevel = levelSeed % 7;
        uint16 methodVersion = methodVersionSeed == 0 ? 1 : methodVersionSeed;

        uint64 observedBlock;
        if (obsMode % 6 == 0) {
            observedBlock = uint64(block.number + 1);
        } else if (obsMode % 6 == 1 && lastObs > 0) {
            observedBlock = lastObs - 1;
        } else {
            uint64 maxObs = uint64(block.number);
            uint64 minObs = lastObs;
            observedBlock = minObs == maxObs ? maxObs : uint64(bound(obsMode, minObs, maxObs));
        }

        vm.recordLogs();
        vm.prank(caller);
        try registry.publish(chainId, token, expectedIdx, reportHash, riskLevel, methodVersion, observedBlock) {
            uint32 countAfter = registry.getAssessmentCount(chainId, token);
            if (countAfter < countBefore || countAfter - countBefore != 1) {
                violatedI1 = true;
            }
            if (pausedBefore) {
                violatedI7 = true;
            }
            bool wasActive = ghostPublishers[caller];
            if (!wasActive) {
                violatedI6 = true;
            }
            ghostRecords[token][countBefore] = ShadowRecord({
                reportHash: reportHash,
                publisher: caller,
                observedBlock: observedBlock,
                publishedAtBlock: uint64(block.number),
                methodVersion: methodVersion,
                riskLevel: riskLevel,
                revokeReason: 0,
                wasActivePublisherAtPublish: wasActive
            });
            ghostCount[token] = countAfter;
            totalPublished++;
            _replayLogs(vm.getRecordedLogs());
        } catch {
            vm.getRecordedLogs();
        }
    }

    function actRevoke(uint8 callerSeed, uint8 tokenSeed, uint8 indexSeed, uint8 reasonSeed) external {
        address caller = callerSeed % 4 == 0 ? ghostOwner : actors[callerSeed % actors.length];
        address token = tokens[tokenSeed % tokens.length];
        uint32 cnt = registry.getAssessmentCount(chainId, token);
        uint32 idx = cnt == 0 ? 0 : uint32(indexSeed % cnt);
        uint8 reason = uint8(reasonSeed % 6);
        bool pausedBefore = registry.paused();
        uint8 prevReason = cnt > 0 ? ghostRecords[token][idx].revokeReason : 0;

        vm.recordLogs();
        vm.prank(caller);
        try registry.revoke(chainId, token, idx, reason) {
            if (prevReason != 0) {
                violatedI4 = true;
            }
            if (pausedBefore && caller != ghostOwner) {
                violatedI7 = true;
            }
            ghostRecords[token][idx].revokeReason = reason;
            totalRevoked++;
            _replayLogs(vm.getRecordedLogs());
        } catch {
            vm.getRecordedLogs();
        }
    }
}

contract AssessmentRegistryInvariantTest is StdInvariant, Test {
    AssessmentRegistry internal registry;
    RegistryHandler internal handler;
    address internal initialAdmin = makeAddr("initialAdmin");
    uint64 internal chainId;

    function setUp() public {
        chainId = uint64(block.chainid);
        vm.roll(100);

        vm.recordLogs();
        registry = new AssessmentRegistry(initialAdmin);
        Vm.Log[] memory deployLogs = vm.getRecordedLogs();

        handler = new RegistryHandler(registry, initialAdmin, deployLogs);
        targetContract(address(handler));
    }

    function invariant_I1_CountMonotonicAndUnitStep() public view {
        assertFalse(handler.violatedI1());
        for (uint256 t = 0; t < handler.tokenCount(); t++) {
            address token = handler.tokens(t);
            assertEq(registry.getAssessmentCount(chainId, token), handler.ghostCount(token));
        }
    }

    function invariant_I2_ContiguousIndices() public {
        for (uint256 t = 0; t < handler.tokenCount(); t++) {
            address token = handler.tokens(t);
            uint32 cnt = registry.getAssessmentCount(chainId, token);
            for (uint32 i = 0; i < cnt; i++) {
                AssessmentRegistry.Assessment memory a = registry.getAssessment(chainId, token, i);
                assertTrue(a.reportHash != bytes32(0));
            }
            vm.expectRevert(
                abi.encodeWithSelector(AssessmentRegistry.NotFoundAssessment.selector, chainId, token, cnt)
            );
            registry.getAssessment(chainId, token, cnt);
        }
    }

    function invariant_I3_ImmutablePublishedFields() public view {
        for (uint256 t = 0; t < handler.tokenCount(); t++) {
            address token = handler.tokens(t);
            uint32 cnt = registry.getAssessmentCount(chainId, token);
            for (uint32 i = 0; i < cnt; i++) {
                AssessmentRegistry.Assessment memory a = registry.getAssessment(chainId, token, i);
                (bytes32 rHash, address pub, uint64 obs,, uint16 ver, uint8 lvl,,) = handler.ghostRecords(token, i);
                assertEq(a.reportHash, rHash);
                assertEq(a.publisher, pub);
                assertEq(a.observedBlock, obs);
                assertEq(a.methodVersion, ver);
                assertEq(a.riskLevel, lvl);
            }
        }
    }

    function invariant_I4_RevocationAtMostOnce() public view {
        assertFalse(handler.violatedI4());
        for (uint256 t = 0; t < handler.tokenCount(); t++) {
            address token = handler.tokens(t);
            uint32 cnt = registry.getAssessmentCount(chainId, token);
            for (uint32 i = 0; i < cnt; i++) {
                AssessmentRegistry.Assessment memory a = registry.getAssessment(chainId, token, i);
                assertLe(a.revokeReason, registry.MAX_REVOKE_REASON());
                (,,,,,, uint8 ghostRevoke,) = handler.ghostRecords(token, i);
                assertEq(a.revokeReason, ghostRevoke);
            }
        }
    }

    function invariant_I5_ObservedBlocksOrderedAndNotFuture() public view {
        for (uint256 t = 0; t < handler.tokenCount(); t++) {
            address token = handler.tokens(t);
            uint32 cnt = registry.getAssessmentCount(chainId, token);
            uint64 prevObs = 0;
            for (uint32 i = 0; i < cnt; i++) {
                AssessmentRegistry.Assessment memory a = registry.getAssessment(chainId, token, i);
                (,,, uint64 pubBlock,,,,) = handler.ghostRecords(token, i);
                assertGe(a.observedBlock, prevObs);
                assertLe(a.observedBlock, pubBlock);
                prevObs = a.observedBlock;
            }
            if (cnt > 0) {
                (, uint64 lastObs) = registry.getSubjectState(chainId, token);
                assertEq(lastObs, prevObs);
            }
        }
    }

    function invariant_I6_PublisherWasActiveAtPublish() public view {
        assertFalse(handler.violatedI6());
        for (uint256 t = 0; t < handler.tokenCount(); t++) {
            address token = handler.tokens(t);
            uint32 cnt = registry.getAssessmentCount(chainId, token);
            for (uint32 i = 0; i < cnt; i++) {
                (,,,,,,, bool wasActive) = handler.ghostRecords(token, i);
                assertTrue(wasActive);
            }
        }
    }

    function invariant_I7_PauseHaltsPublishingAndPublisherRevoke() public view {
        assertFalse(handler.violatedI7());
    }

    function invariant_I8_SingleNonZeroOwnerTwoStepOnly() public view {
        assertFalse(handler.violatedI8());
        assertTrue(registry.owner() != address(0));
        assertEq(registry.owner(), handler.ghostOwner());
        assertEq(registry.pendingOwner(), handler.ghostPendingOwner());
    }

    function invariant_I9_EventReplayedStateMatchesStorage() public view {
        assertFalse(handler.violatedI9UnknownEvent());
        assertEq(registry.owner(), handler.evtOwner());
        assertEq(registry.pendingOwner(), handler.evtPendingOwner());
        assertEq(registry.paused(), handler.evtPaused());

        for (uint256 a = 0; a < handler.actorCount(); a++) {
            address actor = handler.actors(a);
            assertEq(registry.isPublisher(actor), handler.evtPublishers(actor));
        }

        for (uint256 t = 0; t < handler.tokenCount(); t++) {
            address token = handler.tokens(t);
            (uint32 cnt, uint64 lastObs) = registry.getSubjectState(chainId, token);
            assertEq(cnt, handler.evtCount(token));
            assertEq(lastObs, handler.evtLastObserved(token));

            for (uint32 i = 0; i < cnt; i++) {
                AssessmentRegistry.Assessment memory stored = registry.getAssessment(chainId, token, i);
                (bytes32 eHash, address ePub, uint64 eObs, uint16 eVer, uint8 eLvl, uint8 eRev) =
                    handler.evtRecords(token, i);
                assertEq(stored.reportHash, eHash);
                assertEq(stored.publisher, ePub);
                assertEq(stored.observedBlock, eObs);
                assertEq(stored.methodVersion, eVer);
                assertEq(stored.riskLevel, eLvl);
                assertEq(stored.revokeReason, eRev);
            }
        }
    }

    function invariant_I10_BalanceIndependence() public view {
        assertEq(registry.owner(), handler.ghostOwner());
        assertEq(registry.paused(), handler.ghostPaused());
    }
}
