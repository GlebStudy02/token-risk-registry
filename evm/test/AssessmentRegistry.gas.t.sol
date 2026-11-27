// SPDX-License-Identifier: MIT
pragma solidity 0.8.39;

import {Test} from "forge-std/Test.sol";
import {AssessmentRegistry} from "../src/AssessmentRegistry.sol";

/// @notice Gas cost and NF1 scaling tests (1st, 100th, 1000th publish for a single token).
/// @dev Runs with isolate = true in foundry.toml so each external call to AssessmentRegistry
///      is executed as an isolated transaction (including 21,000 intrinsic gas, calldata, and cold SLOADs).
contract AssessmentRegistryGasTest is Test {
    /// @notice NF1 threshold for publishing to a token with existing history under current mainnet (Osaka) gas rules.
    uint256 public constant NF1_MAX_PUBLISH_TX_GAS = 100_000;

    AssessmentRegistry internal registry;
    address internal admin = makeAddr("admin");
    address internal pub = makeAddr("pub");
    address internal token = makeAddr("token");
    uint64 internal chainId;

    function setUp() public {
        chainId = uint64(block.chainid);
        vm.roll(10_000);
        registry = new AssessmentRegistry(admin);
        vm.prank(admin);
        registry.addPublisher(pub);
    }

    function test_NF1_PublishGas_1st_100th_1000th() public {
        uint256 txGas1st;
        uint256 txGas100th;
        uint256 txGas1000th;

        vm.startPrank(pub);
        for (uint32 i = 0; i < 1000; i++) {
            bytes32 reportHash = keccak256(abi.encodePacked("report-", i));
            uint64 obs = uint64(1000 + i);
            registry.publish(chainId, token, i, reportHash, uint8(i % 6), 1, obs);
            if (i == 0) txGas1st = vm.lastFrameGas().gasTotalUsed;
            if (i == 99) txGas100th = vm.lastFrameGas().gasTotalUsed;
            if (i == 999) txGas1000th = vm.lastFrameGas().gasTotalUsed;
        }
        vm.stopPrank();

        emit log_named_uint("txGas_1st", txGas1st);
        emit log_named_uint("txGas_100th", txGas100th);
        emit log_named_uint("txGas_1000th", txGas1000th);

        // O(1) cost: 1000th publish does not grow over 100th publish (small tolerance for calldata zero/non-zero bytes)
        assertLe(txGas1000th, txGas100th + 100);
        // NF1 threshold: <= 100,000 gas for a token with existing history
        assertLe(txGas100th, NF1_MAX_PUBLISH_TX_GAS);
        assertLe(txGas1000th, NF1_MAX_PUBLISH_TX_GAS);
    }

    function test_Snapshot_Publish_1st() public {
        vm.pauseGasMetering();
        bytes32 h = keccak256("snap-1");
        vm.prank(pub);
        vm.resumeGasMetering();
        registry.publish(chainId, token, 0, h, 2, 1, 1000);
    }

    function test_Snapshot_Publish_100th() public {
        vm.pauseGasMetering();
        vm.startPrank(pub);
        for (uint32 i = 0; i < 99; i++) {
            registry.publish(chainId, token, i, keccak256(abi.encodePacked("s", i)), 2, 1, 1000 + i);
        }
        bytes32 h = keccak256("snap-100");
        vm.resumeGasMetering();
        registry.publish(chainId, token, 99, h, 2, 1, 1099);
        vm.pauseGasMetering();
        vm.stopPrank();
    }

    function test_Snapshot_Publish_1000th() public {
        vm.pauseGasMetering();
        vm.startPrank(pub);
        for (uint32 i = 0; i < 999; i++) {
            registry.publish(chainId, token, i, keccak256(abi.encodePacked("s", i)), 2, 1, 1000 + i);
        }
        bytes32 h = keccak256("snap-1000");
        vm.resumeGasMetering();
        registry.publish(chainId, token, 999, h, 2, 1, 1999);
        vm.pauseGasMetering();
        vm.stopPrank();
    }

    function test_Snapshot_Revoke_ByPublisher() public {
        vm.pauseGasMetering();
        vm.prank(pub);
        registry.publish(chainId, token, 0, keccak256("rev-1"), 2, 1, 1000);
        vm.prank(pub);
        vm.resumeGasMetering();
        registry.revoke(chainId, token, 0, 1);
    }

    function test_Snapshot_Revoke_ByAdmin() public {
        vm.pauseGasMetering();
        vm.prank(pub);
        registry.publish(chainId, token, 0, keccak256("rev-2"), 2, 1, 1000);
        vm.prank(admin);
        vm.resumeGasMetering();
        registry.revoke(chainId, token, 0, 3);
    }

    function test_Snapshot_AddPublisher() public {
        vm.pauseGasMetering();
        address newPub = makeAddr("newPub");
        vm.prank(admin);
        vm.resumeGasMetering();
        registry.addPublisher(newPub);
    }

    function test_Snapshot_RemovePublisher() public {
        vm.pauseGasMetering();
        vm.prank(admin);
        vm.resumeGasMetering();
        registry.removePublisher(pub);
    }

    function test_Snapshot_Pause() public {
        vm.pauseGasMetering();
        vm.prank(admin);
        vm.resumeGasMetering();
        registry.pause();
    }

    function test_Snapshot_Unpause() public {
        vm.pauseGasMetering();
        vm.prank(admin);
        registry.pause();
        vm.prank(admin);
        vm.resumeGasMetering();
        registry.unpause();
    }

    function test_Snapshot_TransferOwnership() public {
        vm.pauseGasMetering();
        address nextOwner = makeAddr("nextOwner");
        vm.prank(admin);
        vm.resumeGasMetering();
        registry.transferOwnership(nextOwner);
    }

    function test_Snapshot_AcceptOwnership() public {
        vm.pauseGasMetering();
        address nextOwner = makeAddr("nextOwner");
        vm.prank(admin);
        registry.transferOwnership(nextOwner);
        vm.prank(nextOwner);
        vm.resumeGasMetering();
        registry.acceptOwnership();
    }
}
