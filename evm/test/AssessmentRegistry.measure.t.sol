// SPDX-License-Identifier: MIT
pragma solidity 0.8.39;

import {Test} from "forge-std/Test.sol";
import {Vm} from "forge-std/Vm.sol";
import {AssessmentRegistry} from "../src/AssessmentRegistry.sol";

/// @notice Pure measurement suite (no NF1 threshold assertions) for comparing Osaka and Glamsterdam (amsterdam) gas rules.
/// @dev Under EIP-8037 (amsterdam), Vm.Gas separates regular execution gas (`gasTotalUsed`)
///      from EIP-8037 state creation gas (`gasStateUsed`). Effective tx gas = gasTotalUsed - gasRefunded + gasStateUsed.
contract AssessmentRegistryMeasureTest is Test {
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

    function _logGas(string memory label, Vm.Gas memory g) internal {
        int256 netState = int256(g.gasStateUsed);
        int256 effective = int256(uint256(g.gasTotalUsed)) - int256(g.gasRefunded) + netState;
        emit log_named_uint(string.concat(label, "_regular"), g.gasTotalUsed);
        emit log_named_int(string.concat(label, "_state"), g.gasStateUsed);
        emit log_named_int(string.concat(label, "_refund"), g.gasRefunded);
        emit log_named_int(string.concat(label, "_total_net"), effective);
        emit log_named_int(string.concat(label, "_total_gross"), int256(uint256(g.gasTotalUsed)) + netState);
    }

    function test_Measure_AllOperations() public {
        // 1. Deploy cost (isolated CREATE)
        AssessmentRegistry fresh = new AssessmentRegistry(admin);
        _logGas("deploy", vm.lastFrameGas());
        assertEq(fresh.owner(), admin);

        // 2. Publish 1st, 100th, 1000th
        Vm.Gas memory gPub1;
        Vm.Gas memory gPub100;
        Vm.Gas memory gPub1000;
        vm.startPrank(pub);
        for (uint32 i = 0; i < 1000; i++) {
            bytes32 h = keccak256(abi.encodePacked("report-", i));
            registry.publish(chainId, token, i, h, uint8(i % 6), 1, uint64(1000 + i));
            if (i == 0) gPub1 = vm.lastFrameGas();
            if (i == 99) gPub100 = vm.lastFrameGas();
            if (i == 999) gPub1000 = vm.lastFrameGas();
        }
        vm.stopPrank();
        _logGas("publish_1st", gPub1);
        _logGas("publish_100th", gPub100);
        _logGas("publish_1000th", gPub1000);

        // 3. Revoke by publisher
        vm.prank(pub);
        registry.revoke(chainId, token, 0, 1);
        _logGas("revoke_by_publisher", vm.lastFrameGas());

        // 4. Pause
        vm.prank(admin);
        registry.pause();
        _logGas("pause", vm.lastFrameGas());

        // 5. Revoke by admin (while paused)
        vm.prank(admin);
        registry.revoke(chainId, token, 1, 3);
        _logGas("revoke_by_admin", vm.lastFrameGas());

        // 6. Unpause
        vm.prank(admin);
        registry.unpause();
        _logGas("unpause", vm.lastFrameGas());

        // 7. Add publisher
        address pub2 = makeAddr("pub2");
        vm.prank(admin);
        registry.addPublisher(pub2);
        _logGas("add_publisher", vm.lastFrameGas());

        // 8. Remove publisher
        vm.prank(admin);
        registry.removePublisher(pub2);
        _logGas("remove_publisher", vm.lastFrameGas());

        // 9. Transfer ownership (step 1)
        address nextOwner = makeAddr("nextOwner");
        vm.prank(admin);
        registry.transferOwnership(nextOwner);
        _logGas("transfer_ownership", vm.lastFrameGas());

        // 10. Accept ownership (step 2)
        vm.prank(nextOwner);
        registry.acceptOwnership();
        _logGas("accept_ownership", vm.lastFrameGas());
    }

    /// @notice Diagnostic probe to verify exact EIP-8037 (state creation) and EIP-8038 (state access) gas changes.
    function test_Measure_OpcodeGasProbe() public {
        OpcodeProbe probe = new OpcodeProbe();
        probe.sstoreZeroToNonZero(10, 0xaaaa);

        {
            uint256 g = probe.sstoreZeroToNonZero(1, 0x1234);
            emit log_named_uint("opcode_sstore_0_to_nz_gasleft", g);
            _logGas("frame_sstore_0_to_nz", vm.lastFrameGas());
        }
        {
            uint256 g = probe.sstoreNonZeroToNonZero(1, 0x5678);
            emit log_named_uint("opcode_sstore_nz_to_nz_gasleft", g);
            _logGas("frame_sstore_nz_to_nz", vm.lastFrameGas());
        }
        {
            (uint256 g, uint256 v) = probe.coldSload(2);
            assertEq(v, 0);
            emit log_named_uint("opcode_cold_sload_zero", g);
        }
        {
            (uint256 g, uint256 v) = probe.coldSload(10);
            assertEq(v, 0xaaaa);
            emit log_named_uint("opcode_cold_sload_nonzero", g);
        }
        {
            (uint256 g, uint256 v) = probe.warmSload(2);
            assertEq(v, 0);
            emit log_named_uint("opcode_warm_sload", g);
        }
        {
            (uint256 g, uint256 v) = probe.coldBalance(makeAddr("coldAcc"));
            assertEq(v, 0);
            emit log_named_uint("opcode_cold_balance_empty", g);
        }
        {
            (uint256 g, uint256 v) = probe.coldBalance(address(registry));
            assertEq(v, 0);
            emit log_named_uint("opcode_cold_balance_contract", g);
        }
        {
            (uint256 g, uint256 v) = probe.coldExtCodeSize(address(registry));
            assertGt(v, 0);
            emit log_named_uint("opcode_cold_extcodesize_contract", g);
        }
    }
}

contract OpcodeProbe {
    mapping(uint256 => uint256) public data;

    function sstoreZeroToNonZero(uint256 k, uint256 v) external returns (uint256 used) {
        uint256 g0 = gasleft();
        assembly {
            mstore(0, k)
            mstore(32, 0)
            let slot := keccak256(0, 64)
            sstore(slot, v)
        }
        uint256 g1 = gasleft();
        return g0 - g1;
    }

    function sstoreNonZeroToNonZero(uint256 k, uint256 v) external returns (uint256 used) {
        uint256 g0 = gasleft();
        assembly {
            mstore(0, k)
            mstore(32, 0)
            let slot := keccak256(0, 64)
            sstore(slot, v)
        }
        uint256 g1 = gasleft();
        return g0 - g1;
    }

    function coldSload(uint256 k) external view returns (uint256 used, uint256 val) {
        uint256 g0 = gasleft();
        assembly {
            mstore(0, k)
            mstore(32, 0)
            let slot := keccak256(0, 64)
            val := sload(slot)
        }
        uint256 g1 = gasleft();
        return (g0 - g1, val);
    }

    function warmSload(uint256 k) external view returns (uint256 used, uint256 val) {
        uint256 pre;
        assembly {
            mstore(0, k)
            mstore(32, 0)
            let slot := keccak256(0, 64)
            pre := sload(slot)
        }
        uint256 g0 = gasleft();
        assembly {
            mstore(0, k)
            mstore(32, 0)
            let slot := keccak256(0, 64)
            val := sload(slot)
        }
        uint256 g1 = gasleft();
        return (g0 - g1, val ^ pre);
    }

    function coldBalance(address a) external view returns (uint256 used, uint256 val) {
        uint256 g0 = gasleft();
        assembly {
            val := balance(a)
        }
        uint256 g1 = gasleft();
        return (g0 - g1, val);
    }

    function coldExtCodeSize(address a) external view returns (uint256 used, uint256 val) {
        uint256 g0 = gasleft();
        assembly {
            val := extcodesize(a)
        }
        uint256 g1 = gasleft();
        return (g0 - g1, val);
    }
}
