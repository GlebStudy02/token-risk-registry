#!/usr/bin/env bash
set -euo pipefail

# Deploys AssessmentRegistry via forge script, verifies live state on RPC (K10),
# and writes deployments/eip155-<chainId>.json strictly per interfaces/deployment-file.md.
#
# Usage:
#   RPC_URL=http://127.0.0.1:8545 INITIAL_ADMIN=0x... ./script/deploy.sh [--private-key 0x... | --account <keystore>]

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
EVM_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_DIR="$(cd "$EVM_DIR/.." && pwd)"
ABI_PATH="$REPO_DIR/interfaces/evm/AssessmentRegistry.abi.json"
CONTRACT_VERSION="registry-v1.0.0"

RPC_URL="${RPC_URL:-http://127.0.0.1:8545}"
CHAIN_ID="$(cast chain-id --rpc-url "$RPC_URL")"

if [[ "$CHAIN_ID" == "1" && "${REGISTRY_ALLOW_MAINNET:-false}" != "true" ]]; then
  echo "Refusing mainnet deployment without REGISTRY_ALLOW_MAINNET=true" >&2
  exit 1
fi

if [[ ! -f "$ABI_PATH" ]]; then
  echo "ABI file not found at $ABI_PATH" >&2
  exit 1
fi

cd "$EVM_DIR"
EXPECTED_CHAIN_ID="$CHAIN_ID" forge script script/DeployAssessmentRegistry.s.sol:DeployAssessmentRegistry \
  --rpc-url "$RPC_URL" \
  --broadcast \
  "$@"

BROADCAST_JSON="$EVM_DIR/broadcast/DeployAssessmentRegistry.s.sol/${CHAIN_ID}/run-latest.json"
if [[ ! -f "$BROADCAST_JSON" ]]; then
  echo "Broadcast file not found: $BROADCAST_JSON" >&2
  exit 1
fi

REGISTRY_ADDR="$(jq -r '.transactions[0].contractAddress' "$BROADCAST_JSON")"
DEPLOY_TX="$(jq -r '.transactions[0].hash' "$BROADCAST_JSON")"
DEPLOY_BLOCK_HEX="$(jq -r '.receipts[0].blockNumber' "$BROADCAST_JSON")"
DEPLOY_BLOCK_HASH="$(jq -r '.receipts[0].blockHash' "$BROADCAST_JSON")"
DEPLOY_BLOCK="$(cast to-dec "$DEPLOY_BLOCK_HEX")"

# Live post-deploy state verification against RPC (K10)
LIVE_OWNER="$(cast call "$REGISTRY_ADDR" "owner()(address)" --rpc-url "$RPC_URL")"
LIVE_PAUSED="$(cast call "$REGISTRY_ADDR" "paused()(bool)" --rpc-url "$RPC_URL")"
LIVE_PENDING="$(cast call "$REGISTRY_ADDR" "pendingOwner()(address)" --rpc-url "$RPC_URL")"
LIVE_CODE="$(cast code "$REGISTRY_ADDR" --rpc-url "$RPC_URL")"

if [[ "$LIVE_CODE" == "0x" || -z "$LIVE_CODE" ]]; then
  echo "Post-deploy check failed: no bytecode at $REGISTRY_ADDR" >&2
  exit 1
fi
if [[ "$LIVE_PAUSED" != "false" ]]; then
  echo "Post-deploy check failed: registry is paused" >&2
  exit 1
fi
if [[ "${LIVE_PENDING,,}" != "0x0000000000000000000000000000000000000000" ]]; then
  echo "Post-deploy check failed: pendingOwner is $LIVE_PENDING" >&2
  exit 1
fi
if [[ -n "${INITIAL_ADMIN:-}" && "${LIVE_OWNER,,}" != "${INITIAL_ADMIN,,}" ]]; then
  echo "Post-deploy check failed: owner $LIVE_OWNER != INITIAL_ADMIN $INITIAL_ADMIN" >&2
  exit 1
fi

ABI_SHA256="$(sha256sum "$ABI_PATH" | awk '{print $1}')"
OUT_PATH="$REPO_DIR/deployments/eip155-${CHAIN_ID}.json"
mkdir -p "$REPO_DIR/deployments"

jq -n \
  --arg format "spectre.registry-deployment/1" \
  --arg chain "eip155:${CHAIN_ID}" \
  --arg family "evm" \
  --arg registryChainId "${CHAIN_ID}" \
  --arg registry "${REGISTRY_ADDR}" \
  --arg deployTx "${DEPLOY_TX}" \
  --arg deployBlock "${DEPLOY_BLOCK}" \
  --arg deployBlockHash "${DEPLOY_BLOCK_HASH}" \
  --arg abiSha256 "${ABI_SHA256}" \
  --arg contractVersion "${CONTRACT_VERSION}" \
  '{
    format: $format,
    chain: $chain,
    family: $family,
    registryChainId: $registryChainId,
    registry: $registry,
    implementation: null,
    deployTx: $deployTx,
    deployBlock: $deployBlock,
    deployBlockHash: $deployBlockHash,
    abiSha256: $abiSha256,
    contractVersion: $contractVersion
  }' > "$OUT_PATH"

echo "Verified live state: chainId=${CHAIN_ID} owner=${LIVE_OWNER} paused=${LIVE_PAUSED} pendingOwner=${LIVE_PENDING}"
echo "$OUT_PATH"
