// SPDX-License-Identifier: MIT
pragma solidity 0.8.39;

import {Test} from "forge-std/Test.sol";
import {Pausable} from "@openzeppelin/contracts/utils/Pausable.sol";
import {AssessmentRegistry} from "../src/AssessmentRegistry.sol";

/// @notice Key-compromise incident response scenario (Stage 5, section 3).
///         Compromised publisher A publishes 3 fraudulent assessments across 2 tokens.
///         Admin pauses, removes A, revokes all 3 records on pause with reason=3 (PublisherKeyCompromise),
///         adds publisher B, unpauses; B republishes records with the same report hashes.
contract AssessmentRegistryIncidentTest is Test {
    AssessmentRegistry internal registry;
    address internal admin = makeAddr("admin");
    address internal pubA = makeAddr("publisherA");
    address internal pubB = makeAddr("publisherB");
    address internal token1 = makeAddr("token1");
    address internal token2 = makeAddr("token2");
    uint64 internal chainId;

    bytes32 internal constant HASH_1 = keccak256("incident-report-1");
    bytes32 internal constant HASH_2 = keccak256("incident-report-2");
    bytes32 internal constant HASH_3 = keccak256("incident-report-3");

    function setUp() public {
        chainId = uint64(block.chainid);
        vm.roll(10_000);
        registry = new AssessmentRegistry(admin);
        vm.prank(admin);
        registry.addPublisher(pubA);
    }

    function test_Incident_PublisherKeyCompromise_FullResponse() public {
        // --- Incident phase: compromised publisher A publishes 3 fraudulent records across 2 tokens ---
        vm.startPrank(pubA);
        registry.publish(chainId, token1, 0, HASH_1, uint8(AssessmentRegistry.RiskLevel.Low), 1, 9_900);
        registry.publish(chainId, token1, 1, HASH_2, uint8(AssessmentRegistry.RiskLevel.Low), 1, 9_910);
        registry.publish(chainId, token2, 0, HASH_3, uint8(AssessmentRegistry.RiskLevel.Low), 1, 9_920);
        vm.stopPrank();

        // Postconditions after malicious publishes
        assertEq(registry.getAssessmentCount(chainId, token1), 2);
        assertEq(registry.getAssessmentCount(chainId, token2), 1);
        assertEq(registry.getAssessment(chainId, token1, 0).publisher, pubA);
        assertEq(registry.getAssessment(chainId, token1, 0).reportHash, HASH_1);
        assertEq(registry.getAssessment(chainId, token1, 0).revokeReason, 0);
        assertEq(registry.getAssessment(chainId, token1, 1).publisher, pubA);
        assertEq(registry.getAssessment(chainId, token1, 1).reportHash, HASH_2);
        assertEq(registry.getAssessment(chainId, token1, 1).revokeReason, 0);
        assertEq(registry.getAssessment(chainId, token2, 0).publisher, pubA);
        assertEq(registry.getAssessment(chainId, token2, 0).reportHash, HASH_3);
        assertEq(registry.getAssessment(chainId, token2, 0).revokeReason, 0);

        // --- Response phase (10 transactions: pause -> last re-publish) ---

        // Tx 1: admin pauses registry
        vm.prank(admin);
        registry.pause();
        assertTrue(registry.paused());
        // Compromised publisher A cannot publish while paused
        vm.prank(pubA);
        vm.expectRevert(Pausable.EnforcedPause.selector);
        registry.publish(chainId, token2, 1, keccak256("blocked"), 1, 1, 9_925);

        // Tx 2: admin removes compromised publisher A while paused
        vm.prank(admin);
        registry.removePublisher(pubA);
        assertFalse(registry.isPublisher(pubA));

        // Tx 3-5: admin revokes all 3 fraudulent records while paused with reason 3 (PublisherKeyCompromise)
        uint8 reason = uint8(AssessmentRegistry.RevokeReason.PublisherKeyCompromise);
        assertEq(reason, 3);
        vm.startPrank(admin);
        registry.revoke(chainId, token1, 0, reason);
        registry.revoke(chainId, token1, 1, reason);
        registry.revoke(chainId, token2, 0, reason);
        vm.stopPrank();

        // Postconditions after revocations: records preserved, revoked with reason 3, hashes intact
        AssessmentRegistry.Assessment memory r1 = registry.getAssessment(chainId, token1, 0);
        AssessmentRegistry.Assessment memory r2 = registry.getAssessment(chainId, token1, 1);
        AssessmentRegistry.Assessment memory r3 = registry.getAssessment(chainId, token2, 0);
        assertEq(r1.revokeReason, 3);
        assertEq(r1.reportHash, HASH_1);
        assertEq(r1.publisher, pubA);
        assertEq(r2.revokeReason, 3);
        assertEq(r2.reportHash, HASH_2);
        assertEq(r2.publisher, pubA);
        assertEq(r3.revokeReason, 3);
        assertEq(r3.reportHash, HASH_3);
        assertEq(r3.publisher, pubA);
        assertEq(registry.getAssessmentCount(chainId, token1), 2);
        assertEq(registry.getAssessmentCount(chainId, token2), 1);

        // Tx 6: admin adds clean publisher B while paused
        vm.prank(admin);
        registry.addPublisher(pubB);
        assertTrue(registry.isPublisher(pubB));

        // Tx 7: admin unpauses registry
        vm.prank(admin);
        registry.unpause();
        assertFalse(registry.paused());

        // Postcondition: removed publisher A still cannot publish after unpause
        vm.prank(pubA);
        vm.expectRevert(abi.encodeWithSelector(AssessmentRegistry.UnauthorizedPublisher.selector, pubA));
        registry.publish(chainId, token2, 1, keccak256("still-blocked"), 1, 1, 9_930);

        // Tx 8-10: clean publisher B republishes records with the same report hashes
        vm.startPrank(pubB);
        registry.publish(chainId, token1, 2, HASH_1, uint8(AssessmentRegistry.RiskLevel.High), 1, 9_950);
        registry.publish(chainId, token1, 3, HASH_2, uint8(AssessmentRegistry.RiskLevel.Critical), 1, 9_960);
        registry.publish(chainId, token2, 1, HASH_3, uint8(AssessmentRegistry.RiskLevel.Medium), 1, 9_970);
        vm.stopPrank();

        // Final postconditions: counts incremented, new active records by B with matching hashes, old revoked records preserved
        assertEq(registry.getAssessmentCount(chainId, token1), 4);
        assertEq(registry.getAssessmentCount(chainId, token2), 2);

        AssessmentRegistry.Assessment memory n1 = registry.getAssessment(chainId, token1, 2);
        AssessmentRegistry.Assessment memory n2 = registry.getAssessment(chainId, token1, 3);
        AssessmentRegistry.Assessment memory n3 = registry.getAssessment(chainId, token2, 1);

        assertEq(n1.publisher, pubB);
        assertEq(n1.reportHash, HASH_1);
        assertEq(n1.riskLevel, uint8(AssessmentRegistry.RiskLevel.High));
        assertEq(n1.revokeReason, 0);

        assertEq(n2.publisher, pubB);
        assertEq(n2.reportHash, HASH_2);
        assertEq(n2.riskLevel, uint8(AssessmentRegistry.RiskLevel.Critical));
        assertEq(n2.revokeReason, 0);

        assertEq(n3.publisher, pubB);
        assertEq(n3.reportHash, HASH_3);
        assertEq(n3.riskLevel, uint8(AssessmentRegistry.RiskLevel.Medium));
        assertEq(n3.revokeReason, 0);

        // Verify read helpers return latest (active) assessments by B
        (uint32 latestIdx1, AssessmentRegistry.Assessment memory latest1) = registry.getLatestAssessment(chainId, token1);
        (uint32 latestIdx2, AssessmentRegistry.Assessment memory latest2) = registry.getLatestAssessment(chainId, token2);
        assertEq(latestIdx1, 3);
        assertEq(latest1.publisher, pubB);
        assertEq(latest1.reportHash, HASH_2);
        assertEq(latest1.revokeReason, 0);
        assertEq(latestIdx2, 1);
        assertEq(latest2.publisher, pubB);
        assertEq(latest2.reportHash, HASH_3);
        assertEq(latest2.revokeReason, 0);

        // Verify verifyAssessment works on both revoked old records and active new records
        (bool existsOld, bool revokedOld, uint8 reasonOld) = registry.verifyAssessment(chainId, token1, 0, HASH_1);
        assertTrue(existsOld);
        assertTrue(revokedOld);
        assertEq(reasonOld, 3);
        (bool existsNew, bool revokedNew, uint8 reasonNew) = registry.verifyAssessment(chainId, token1, 2, HASH_1);
        assertTrue(existsNew);
        assertFalse(revokedNew);
        assertEq(reasonNew, 0);
    }
}
