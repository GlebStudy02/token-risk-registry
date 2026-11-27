// SPDX-License-Identifier: MIT
pragma solidity 0.8.39;

import {Test} from "forge-std/Test.sol";
import {Ownable} from "@openzeppelin/contracts/access/Ownable.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";
import {AssessmentRegistry} from "../src/AssessmentRegistry.sol";

/// @notice Unit tests derived strictly from section 7 (O1-O10) and security requirements of spec/requirements.md.
contract AssessmentRegistryTest is Test {
    AssessmentRegistry internal registry;

    address internal admin = makeAddr("admin");
    address internal nextAdmin = makeAddr("nextAdmin");
    address internal pub1 = makeAddr("pub1");
    address internal pub2 = makeAddr("pub2");
    address internal stranger = makeAddr("stranger");
    address internal tokenA = makeAddr("tokenA");
    address internal tokenB = makeAddr("tokenB");

    uint64 internal chainId;
    bytes32 internal constant HASH_1 = keccak256("report-1");
    bytes32 internal constant HASH_2 = keccak256("report-2");

    function setUp() public {
        chainId = uint64(block.chainid);
        vm.roll(100);
        registry = new AssessmentRegistry(admin);
    }

    // O1: Initialization
    function test_O1_Init_Success() public {
        vm.expectEmit(true, true, false, true);
        emit Ownable.OwnershipTransferred(address(0), admin);
        AssessmentRegistry fresh = new AssessmentRegistry(admin);

        assertEq(fresh.owner(), admin);
        assertEq(fresh.pendingOwner(), address(0));
        assertFalse(fresh.paused());
        assertFalse(fresh.isPublisher(admin));
        assertFalse(fresh.isPublisher(pub1));
    }

    function test_O1_Init_RevertInvalidInput_ZeroAdmin() public {
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableInvalidOwner.selector, address(0)));
        new AssessmentRegistry(address(0));
    }

    // O2: Publish assessment
    function test_O2_Publish_Success() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.expectEmit(true, true, true, true, address(registry));
        emit AssessmentRegistry.AssessmentPublished(chainId, tokenA, 0, HASH_1, 0, 1, 90, pub1);
        vm.prank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 0, 1, 90);

        assertEq(registry.getAssessmentCount(chainId, tokenA), 1);
        (uint32 countA, uint64 lastObsA) = registry.getSubjectState(chainId, tokenA);
        assertEq(countA, 1);
        assertEq(lastObsA, 90);
        assertEq(registry.getAssessmentCount(chainId, tokenB), 0);

        AssessmentRegistry.Assessment memory a0 = registry.getAssessment(chainId, tokenA, 0);
        assertEq(a0.reportHash, HASH_1);
        assertEq(a0.publisher, pub1);
        assertEq(a0.observedBlock, 90);
        assertEq(a0.methodVersion, 1);
        assertEq(a0.riskLevel, 0);
        assertEq(a0.revokeReason, 0);

        for (uint8 lvl = 1; lvl <= 5; lvl++) {
            uint64 obs = lvl == 1 ? 90 : uint64(block.number);
            bytes32 h = keccak256(abi.encodePacked("report-", lvl));
            vm.expectEmit(true, true, true, true, address(registry));
            emit AssessmentRegistry.AssessmentPublished(chainId, tokenA, lvl, h, lvl, uint16(lvl + 1), obs, pub1);
            vm.prank(pub1);
            registry.publish(chainId, tokenA, lvl, h, lvl, uint16(lvl + 1), obs);
        }
        assertEq(registry.getAssessmentCount(chainId, tokenA), 6);
    }

    function test_O2_Publish_RevertPaused() public {
        vm.startPrank(admin);
        registry.addPublisher(pub1);
        registry.pause();
        vm.stopPrank();

        vm.prank(stranger);
        vm.expectRevert(Pausable.EnforcedPause.selector);
        registry.publish(chainId + 1, address(0), 99, bytes32(0), 99, 0, uint64(block.number + 10));

        vm.prank(pub1);
        vm.expectRevert(Pausable.EnforcedPause.selector);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);
    }

    function test_O2_Publish_RevertUnauthorized_NotPublisher() public {
        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.UnauthorizedPublisher.selector, stranger));
        registry.publish(chainId + 1, address(0), 0, bytes32(0), 99, 0, uint64(block.number + 1));

        vm.prank(admin);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.UnauthorizedPublisher.selector, admin));
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);

        vm.startPrank(admin);
        registry.addPublisher(pub1);
        registry.removePublisher(pub1);
        vm.stopPrank();

        vm.prank(pub1);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.UnauthorizedPublisher.selector, pub1));
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);
    }

    function test_O2_Publish_RevertInvalidInput_WrongChainId() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(pub1);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.InvalidChainId.selector, block.chainid, chainId + 1));
        registry.publish(chainId + 1, tokenA, 0, HASH_1, 1, 1, 90);
    }

    function test_O2_Publish_RevertInvalidInput_ZeroToken() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(pub1);
        vm.expectRevert(AssessmentRegistry.InvalidTokenAddress.selector);
        registry.publish(chainId, address(0), 0, HASH_1, 1, 1, 90);
    }

    function test_O2_Publish_RevertInvalidInput_ZeroReportHash() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(pub1);
        vm.expectRevert(AssessmentRegistry.InvalidReportHash.selector);
        registry.publish(chainId, tokenA, 0, bytes32(0), 1, 1, 90);
    }

    function test_O2_Publish_RevertInvalidInput_ZeroMethodVersion() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(pub1);
        vm.expectRevert(AssessmentRegistry.InvalidMethodVersion.selector);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 0, 90);
    }

    function test_O2_Publish_RevertInvalidInput_InvalidRiskLevel() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(pub1);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.InvalidRiskLevel.selector, uint8(6)));
        registry.publish(chainId, tokenA, 0, HASH_1, 6, 1, 90);
    }

    function test_O2_Publish_RevertInvalidInput_FutureObservedBlock() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        uint64 futureBlock = uint64(block.number + 1);
        vm.prank(pub1);
        vm.expectRevert(
            abi.encodeWithSelector(AssessmentRegistry.InvalidObservedBlock.selector, futureBlock, block.number)
        );
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, futureBlock);
    }

    function test_O2_Publish_RevertConflict_ObservedBlockOrder() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);

        vm.prank(pub1);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.ConflictObservedBlockOrder.selector, 89, 90));
        registry.publish(chainId, tokenA, 999, HASH_2, 2, 1, 89);
    }

    function test_O2_Publish_RevertConflict_UnexpectedIndex() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(pub1);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.ConflictUnexpectedIndex.selector, 1, 0));
        registry.publish(chainId, tokenA, 1, HASH_1, 1, 1, 90);

        vm.prank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);

        vm.prank(pub1);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.ConflictUnexpectedIndex.selector, 0, 1));
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);
    }

    function test_O2_Publish_RevertConflict_CountOverflow() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        bytes32 key = registry.subjectKey(chainId, tokenA);
        bytes32 subjectSlot = keccak256(abi.encode(key, uint256(3)));
        uint256 packed = uint256(type(uint32).max) | (uint256(50) << 32);
        vm.store(address(registry), subjectSlot, bytes32(packed));

        assertEq(registry.getAssessmentCount(chainId, tokenA), type(uint32).max);

        vm.prank(pub1);
        vm.expectRevert(AssessmentRegistry.ConflictCountOverflow.selector);
        registry.publish(chainId, tokenA, type(uint32).max, HASH_1, 1, 1, 90);
    }

    // O3: Revoke assessment
    function test_O3_Revoke_ByPublisher_Success() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.startPrank(pub1);
        for (uint8 r = 1; r <= 4; r++) {
            registry.publish(chainId, tokenA, r - 1, HASH_1, 2, 3, 80 + r);
            vm.expectEmit(true, true, true, true, address(registry));
            emit AssessmentRegistry.AssessmentRevoked(chainId, tokenA, r - 1, r, pub1);
            registry.revoke(chainId, tokenA, r - 1, r);

            AssessmentRegistry.Assessment memory a = registry.getAssessment(chainId, tokenA, r - 1);
            assertEq(a.revokeReason, r);
            assertEq(a.reportHash, HASH_1);
            assertEq(a.publisher, pub1);
            assertEq(a.observedBlock, 80 + r);
            assertEq(a.methodVersion, 3);
            assertEq(a.riskLevel, 2);
        }
        vm.stopPrank();

        (uint32 cnt, uint64 lastObs) = registry.getSubjectState(chainId, tokenA);
        assertEq(cnt, 4);
        assertEq(lastObs, 84);
    }

    function test_O3_Revoke_ByAdmin_AndWhilePaused_Success() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.startPrank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);
        registry.publish(chainId, tokenA, 1, HASH_2, 2, 1, 95);
        vm.stopPrank();

        vm.expectEmit(true, true, true, true, address(registry));
        emit AssessmentRegistry.AssessmentRevoked(chainId, tokenA, 0, 3, admin);
        vm.prank(admin);
        registry.revoke(chainId, tokenA, 0, 3);
        assertEq(registry.getAssessment(chainId, tokenA, 0).revokeReason, 3);

        vm.startPrank(admin);
        registry.pause();
        vm.expectEmit(true, true, true, true, address(registry));
        emit AssessmentRegistry.AssessmentRevoked(chainId, tokenA, 1, 3, admin);
        registry.revoke(chainId, tokenA, 1, 3);
        vm.stopPrank();
        assertEq(registry.getAssessment(chainId, tokenA, 1).revokeReason, 3);
    }

    function test_O3_Revoke_RevertInvalidInput_ReasonsAndKeys() public {
        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.InvalidRevokeReason.selector, uint8(0)));
        registry.revoke(chainId, tokenA, 99, 0);

        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.InvalidRevokeReason.selector, uint8(5)));
        registry.revoke(chainId, tokenA, 99, 5);

        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.InvalidChainId.selector, block.chainid, chainId + 1));
        registry.revoke(chainId + 1, tokenA, 0, 1);

        vm.prank(stranger);
        vm.expectRevert(AssessmentRegistry.InvalidTokenAddress.selector);
        registry.revoke(chainId, address(0), 0, 1);
    }

    function test_O3_Revoke_RevertNotFound() public {
        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.NotFoundAssessment.selector, chainId, tokenA, 0));
        registry.revoke(chainId, tokenA, 0, 1);
    }

    function test_O3_Revoke_RevertUnauthorized() public {
        vm.startPrank(admin);
        registry.addPublisher(pub1);
        registry.addPublisher(pub2);
        vm.stopPrank();

        vm.prank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);

        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.UnauthorizedRevoker.selector, stranger));
        registry.revoke(chainId, tokenA, 0, 1);

        vm.prank(pub2);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.UnauthorizedRevoker.selector, pub2));
        registry.revoke(chainId, tokenA, 0, 1);

        vm.prank(admin);
        registry.removePublisher(pub1);

        vm.prank(pub1);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.UnauthorizedRevoker.selector, pub1));
        registry.revoke(chainId, tokenA, 0, 1);
    }

    function test_O3_Revoke_RevertPaused_PublisherWhilePaused() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);

        vm.prank(admin);
        registry.pause();

        vm.prank(pub1);
        vm.expectRevert(Pausable.EnforcedPause.selector);
        registry.revoke(chainId, tokenA, 0, 1);

        vm.prank(admin);
        registry.revoke(chainId, tokenA, 0, 3);

        vm.prank(pub1);
        vm.expectRevert(Pausable.EnforcedPause.selector);
        registry.revoke(chainId, tokenA, 0, 1);
    }

    function test_O3_Revoke_RevertConflict_AlreadyRevoked() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.startPrank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);
        registry.revoke(chainId, tokenA, 0, 1);

        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.ConflictAlreadyRevoked.selector, 0));
        registry.revoke(chainId, tokenA, 0, 2);
        vm.stopPrank();

        vm.prank(admin);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.ConflictAlreadyRevoked.selector, 0));
        registry.revoke(chainId, tokenA, 0, 3);
    }

    // O4 & O5: Publisher management
    function test_O4_AddPublisher_Success_AlsoWhilePaused() public {
        vm.startPrank(admin);
        registry.pause();
        vm.expectEmit(true, false, false, true, address(registry));
        emit AssessmentRegistry.PublisherAdded(pub1);
        registry.addPublisher(pub1);
        vm.stopPrank();
        assertTrue(registry.isPublisher(pub1));
    }

    function test_O4_AddPublisher_RevertUnauthorized() public {
        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, stranger));
        registry.addPublisher(pub1);
    }

    function test_O4_AddPublisher_RevertInvalidInput_ZeroAddress() public {
        vm.prank(admin);
        vm.expectRevert(AssessmentRegistry.InvalidPublisherAddress.selector);
        registry.addPublisher(address(0));
    }

    function test_O4_AddPublisher_RevertConflict_AlreadyActive() public {
        vm.startPrank(admin);
        registry.addPublisher(pub1);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.ConflictPublisherAlreadyActive.selector, pub1));
        registry.addPublisher(pub1);
        vm.stopPrank();
    }

    function test_O5_RemovePublisher_Success_PreservesRecordsAndWorksOnPause() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 3, 1, 90);

        vm.startPrank(admin);
        registry.pause();
        vm.expectEmit(true, false, false, true, address(registry));
        emit AssessmentRegistry.PublisherRemoved(pub1);
        registry.removePublisher(pub1);
        vm.stopPrank();

        assertFalse(registry.isPublisher(pub1));
        AssessmentRegistry.Assessment memory a = registry.getAssessment(chainId, tokenA, 0);
        assertEq(a.reportHash, HASH_1);
        assertEq(a.revokeReason, 0);
    }

    function test_O5_RemovePublisher_RevertUnauthorized() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, stranger));
        registry.removePublisher(pub1);
    }

    function test_O5_RemovePublisher_RevertConflict_NotActive() public {
        vm.prank(admin);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.ConflictPublisherNotActive.selector, pub1));
        registry.removePublisher(pub1);
    }

    // O6 & O7: Pause management
    function test_O6_Pause_Success() public {
        vm.expectEmit(false, false, false, true, address(registry));
        emit Pausable.Paused(admin);
        vm.prank(admin);
        registry.pause();
        assertTrue(registry.paused());
    }

    function test_O6_Pause_RevertUnauthorized() public {
        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, stranger));
        registry.pause();
    }

    function test_O6_Pause_RevertConflict_AlreadyPaused() public {
        vm.startPrank(admin);
        registry.pause();
        vm.expectRevert(AssessmentRegistry.ConflictAlreadyPaused.selector);
        registry.pause();
        vm.stopPrank();
    }

    function test_O7_Unpause_Success() public {
        vm.startPrank(admin);
        registry.pause();
        vm.expectEmit(false, false, false, true, address(registry));
        emit Pausable.Unpaused(admin);
        registry.unpause();
        vm.stopPrank();
        assertFalse(registry.paused());
    }

    function test_O7_Unpause_RevertUnauthorized() public {
        vm.prank(admin);
        registry.pause();

        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, stranger));
        registry.unpause();
    }

    function test_O7_Unpause_RevertConflict_NotPaused() public {
        vm.prank(admin);
        vm.expectRevert(AssessmentRegistry.ConflictNotPaused.selector);
        registry.unpause();
    }

    // O8 & O9: Two-step ownership transfer + disabled renounceOwnership
    function test_O8_TransferOwnership_SuccessAndCancelOnPause() public {
        vm.startPrank(admin);
        registry.pause();

        vm.expectEmit(true, true, false, true, address(registry));
        emit Ownable2StepEvents.OwnershipTransferStarted(admin, nextAdmin);
        registry.transferOwnership(nextAdmin);

        assertEq(registry.owner(), admin);
        assertEq(registry.pendingOwner(), nextAdmin);

        vm.expectEmit(true, true, false, true, address(registry));
        emit Ownable2StepEvents.OwnershipTransferStarted(admin, address(0));
        registry.transferOwnership(address(0));

        assertEq(registry.owner(), admin);
        assertEq(registry.pendingOwner(), address(0));
        vm.stopPrank();
    }

    function test_O8_TransferOwnership_RevertUnauthorized() public {
        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, stranger));
        registry.transferOwnership(nextAdmin);
    }

    function test_O9_AcceptOwnership_SuccessOnPause() public {
        vm.startPrank(admin);
        registry.pause();
        registry.transferOwnership(nextAdmin);
        vm.stopPrank();

        vm.expectEmit(true, true, false, true, address(registry));
        emit Ownable.OwnershipTransferred(admin, nextAdmin);
        vm.prank(nextAdmin);
        registry.acceptOwnership();

        assertEq(registry.owner(), nextAdmin);
        assertEq(registry.pendingOwner(), address(0));

        vm.prank(admin);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, admin));
        registry.unpause();

        vm.prank(nextAdmin);
        registry.unpause();
        assertFalse(registry.paused());
    }

    function test_O9_AcceptOwnership_RevertUnauthorized() public {
        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, stranger));
        registry.acceptOwnership();

        vm.prank(admin);
        registry.transferOwnership(nextAdmin);

        vm.prank(admin);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, admin));
        registry.acceptOwnership();

        vm.prank(stranger);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, stranger));
        registry.acceptOwnership();
    }

    function test_RenounceOwnership_AlwaysReverts() public {
        vm.prank(admin);
        vm.expectRevert(AssessmentRegistry.ConflictRenounceOwnershipDisabled.selector);
        registry.renounceOwnership();

        vm.prank(stranger);
        vm.expectRevert(AssessmentRegistry.ConflictRenounceOwnershipDisabled.selector);
        registry.renounceOwnership();
    }

    // O10: Reads
    function test_O10_Reads_SuccessAndWorkOnPause() public {
        vm.prank(admin);
        registry.addPublisher(pub1);

        vm.startPrank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);
        registry.publish(chainId, tokenA, 1, HASH_2, 4, 2, 95);
        registry.revoke(chainId, tokenA, 1, 2);
        vm.stopPrank();

        vm.prank(admin);
        registry.pause();

        assertEq(registry.subjectKey(chainId, tokenA), keccak256(abi.encode(chainId, tokenA)));
        assertEq(registry.getAssessmentCount(chainId, tokenA), 2);
        assertEq(registry.getAssessmentCount(chainId, tokenB), 0);

        (uint32 latestIdx, AssessmentRegistry.Assessment memory latest) = registry.getLatestAssessment(chainId, tokenA);
        assertEq(latestIdx, 1);
        assertEq(latest.reportHash, HASH_2);
        assertEq(latest.revokeReason, 2);

        (bool matches0, bool revoked0, uint8 reason0) = registry.verifyAssessment(chainId, tokenA, 0, HASH_1);
        assertTrue(matches0);
        assertFalse(revoked0);
        assertEq(reason0, 0);

        (bool wrongMatches0, bool wrongRevoked0, uint8 wrongReason0) =
            registry.verifyAssessment(chainId, tokenA, 0, HASH_2);
        assertFalse(wrongMatches0);
        assertFalse(wrongRevoked0);
        assertEq(wrongReason0, 0);

        (bool matches1, bool revoked1, uint8 reason1) = registry.verifyAssessment(chainId, tokenA, 1, HASH_2);
        assertTrue(matches1);
        assertTrue(revoked1);
        assertEq(reason1, 2);

        assertTrue(registry.isPublisher(pub1));
        assertTrue(registry.paused());
        assertEq(registry.owner(), admin);
        assertEq(registry.pendingOwner(), address(0));
    }

    function test_O10_GetAssessment_RevertNotFound() public {
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.NotFoundAssessment.selector, chainId, tokenA, 0));
        registry.getAssessment(chainId, tokenA, 0);
    }

    function test_O10_VerifyAssessment_RevertNotFound() public {
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.NotFoundAssessment.selector, chainId, tokenA, 0));
        registry.verifyAssessment(chainId, tokenA, 0, HASH_1);
    }

    function test_O10_GetLatestAssessment_RevertNotFound() public {
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.NotFoundAnyAssessment.selector, chainId, tokenA));
        registry.getLatestAssessment(chainId, tokenA);
    }

    // B11: No Ether accepted and balance independence
    function test_B11_RejectsEthAndIgnoresForcedBalance() public {
        vm.deal(stranger, 1 ether);
        vm.prank(stranger);
        (bool ok,) = address(registry).call{value: 0.1 ether}("");
        assertFalse(ok);

        vm.deal(address(registry), 5 ether);
        assertEq(address(registry).balance, 5 ether);

        vm.prank(admin);
        registry.addPublisher(pub1);
        vm.prank(pub1);
        registry.publish(chainId, tokenA, 0, HASH_1, 1, 1, 90);

        assertEq(registry.getAssessmentCount(chainId, tokenA), 1);
        assertEq(address(registry).balance, 5 ether);
    }
}

interface Ownable2StepEvents {
    event OwnershipTransferStarted(address indexed previousOwner, address indexed newOwner);
}
