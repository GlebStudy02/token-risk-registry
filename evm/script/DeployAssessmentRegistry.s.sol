// SPDX-License-Identifier: MIT
pragma solidity 0.8.39;

import {Script, console2} from "forge-std/Script.sol";
import {AssessmentRegistry} from "../src/AssessmentRegistry.sol";

/// @notice Deploys AssessmentRegistry and verifies post-deploy state (K10).
/// @dev For mainnet (chainid == 1), requires REGISTRY_ALLOW_MAINNET=true.
///      Use script/deploy.sh to broadcast, verify live RPC state, and write deployments/eip155-<chainId>.json.
contract DeployAssessmentRegistry is Script {
    string public constant CONTRACT_VERSION = "registry-v1.0.0";

    function run() external returns (AssessmentRegistry registry) {
        if (block.chainid == 1) {
            bool allowMainnet = vm.envOr("REGISTRY_ALLOW_MAINNET", false);
            require(allowMainnet, "Mainnet deployment requires REGISTRY_ALLOW_MAINNET=true");
        }

        uint256 expectedChainId = vm.envOr("EXPECTED_CHAIN_ID", block.chainid);
        require(block.chainid == expectedChainId, "Unexpected chainId");

        // Compute SHA-256 of exact ABI file bytes
        bytes memory abiBytes = vm.readFileBinary("../interfaces/evm/AssessmentRegistry.abi.json");
        bytes32 abiSha256 = sha256(abiBytes);

        vm.startBroadcast();
        address initialAdmin = vm.envOr("INITIAL_ADMIN", msg.sender);
        require(initialAdmin != address(0), "INITIAL_ADMIN must be non-zero");
        registry = new AssessmentRegistry(initialAdmin);
        vm.stopBroadcast();

        // Post-deployment state verification (K10: admin, pause, pendingOwner, code, chainId)
        require(address(registry).code.length > 0, "Registry has no bytecode");
        require(registry.owner() == initialAdmin, "Owner mismatch");
        require(!registry.paused(), "Registry must start unpaused");
        require(registry.pendingOwner() == address(0), "Pending owner must be zero");

        console2.log("chainId:", block.chainid);
        console2.log("registry:", address(registry));
        console2.log("initialAdmin:", initialAdmin);
        console2.log("paused:", registry.paused());
        console2.logBytes32(abiSha256);
    }
}
