#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.foundry/bin:$HOME/.local/bin:$PATH"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/../../.." && pwd)"
PORT="${ANVIL_PORT:-18546}"
RPC="http://127.0.0.1:${PORT}"

# Default Anvil accounts: 0=admin, 1=pubA, 2=pubB
PK_ADMIN="0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80"
ADDR_ADMIN="0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266"
PK_A="0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d"
ADDR_A="0x70997970C51812dc3A010C7d01b50e0d17dc79C8"
PK_B="0x5de4111afa1a4b94908f83103eb1f1706367c2e68ca870fc3fb9a804cdab365a"
ADDR_B="0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC"

TOKEN_1="0x0000000000000000000000000000000000001001"
TOKEN_2="0x0000000000000000000000000000000000001002"
HASH_1="$(cast keccak "incident-report-1")"
HASH_2="$(cast keccak "incident-report-2")"
HASH_3="$(cast keccak "incident-report-3")"

anvil --port "$PORT" --hardfork osaka --silent > /tmp/anvil-incident.log 2>&1 &
ANVIL_PID=$!
trap 'kill "$ANVIL_PID" 2>/dev/null || true; wait "$ANVIL_PID" 2>/dev/null || true' EXIT

for _ in $(seq 1 20); do
  if cast chain-id --rpc-url "$RPC" >/dev/null 2>&1; then break; fi
  sleep 0.2
done

CHAIN_ID="$(cast chain-id --rpc-url "$RPC")"
# Deploy AssessmentRegistry
cd "$REPO_DIR/evm"
DEPLOY_JSON="$(forge create src/AssessmentRegistry.sol:AssessmentRegistry \
  --rpc-url "$RPC" --private-key "$PK_ADMIN" --broadcast --json \
  --constructor-args "$ADDR_ADMIN")"
REG="$(echo "$DEPLOY_JSON" | jq -r '.deployedTo')"

# Setup: add publisher A
cast send --rpc-url "$RPC" --private-key "$PK_ADMIN" "$REG" "addPublisher(address)" "$ADDR_A" --json >/dev/null

send_step() {
  local label="$1"
  local pk="$2"
  shift 2
  local j
  j="$(cast send --rpc-url "$RPC" --private-key "$pk" "$REG" "$@" --json)"
  local tx blk gas status
  tx="$(echo "$j" | jq -r '.transactionHash')"
  blk="$(cast to-dec "$(echo "$j" | jq -r '.blockNumber')")"
  gas="$(cast to-dec "$(echo "$j" | jq -r '.gasUsed')")"
  status="$(echo "$j" | jq -r '.status')"
  if [[ "$status" != "0x1" ]]; then
    echo "FAILED step $label" >&2
    exit 1
  fi
  echo "${label}|${tx}|${blk}|${gas}"
}

CUR_BLK="$(cast block-number --rpc-url "$RPC")"
echo "registry=${REG} chainId=${CHAIN_ID} startBlock=${CUR_BLK}"

# Malicious publishes by compromised publisher A (3 txs across 2 tokens)
S_M1="$(send_step "incident_01_pubA_t1_i0" "$PK_A" "publish(uint64,address,uint32,bytes32,uint8,uint16,uint64)" "$CHAIN_ID" "$TOKEN_1" 0 "$HASH_1" 1 1 "$CUR_BLK")"
echo "$S_M1"
S_M2="$(send_step "incident_02_pubA_t1_i1" "$PK_A" "publish(uint64,address,uint32,bytes32,uint8,uint16,uint64)" "$CHAIN_ID" "$TOKEN_1" 1 "$HASH_2" 1 1 "$CUR_BLK")"
echo "$S_M2"
S_M3="$(send_step "incident_03_pubA_t2_i0" "$PK_A" "publish(uint64,address,uint32,bytes32,uint8,uint16,uint64)" "$CHAIN_ID" "$TOKEN_2" 0 "$HASH_3" 1 1 "$CUR_BLK")"
echo "$S_M3"

# Response phase (10 txs: pause -> last re-publish)
S_R01="$(send_step "resp_01_pause" "$PK_ADMIN" "pause()")"
echo "$S_R01"
PAUSE_BLK="$(echo "$S_R01" | cut -d'|' -f3)"

S_R02="$(send_step "resp_02_remove_pubA" "$PK_ADMIN" "removePublisher(address)" "$ADDR_A")"
echo "$S_R02"
S_R03="$(send_step "resp_03_revoke_t1_i0" "$PK_ADMIN" "revoke(uint64,address,uint32,uint8)" "$CHAIN_ID" "$TOKEN_1" 0 3)"
echo "$S_R03"
S_R04="$(send_step "resp_04_revoke_t1_i1" "$PK_ADMIN" "revoke(uint64,address,uint32,uint8)" "$CHAIN_ID" "$TOKEN_1" 1 3)"
echo "$S_R04"
S_R05="$(send_step "resp_05_revoke_t2_i0" "$PK_ADMIN" "revoke(uint64,address,uint32,uint8)" "$CHAIN_ID" "$TOKEN_2" 0 3)"
echo "$S_R05"
S_R06="$(send_step "resp_06_add_pubB" "$PK_ADMIN" "addPublisher(address)" "$ADDR_B")"
echo "$S_R06"
S_R07="$(send_step "resp_07_unpause" "$PK_ADMIN" "unpause()")"
echo "$S_R07"

OBS_B="$(cast block-number --rpc-url "$RPC")"
S_R08="$(send_step "resp_08_repub_t1_i2" "$PK_B" "publish(uint64,address,uint32,bytes32,uint8,uint16,uint64)" "$CHAIN_ID" "$TOKEN_1" 2 "$HASH_1" 3 1 "$OBS_B")"
echo "$S_R08"
S_R09="$(send_step "resp_09_repub_t1_i3" "$PK_B" "publish(uint64,address,uint32,bytes32,uint8,uint16,uint64)" "$CHAIN_ID" "$TOKEN_1" 3 "$HASH_2" 4 1 "$OBS_B")"
echo "$S_R09"
S_R10="$(send_step "resp_10_repub_t2_i1" "$PK_B" "publish(uint64,address,uint32,bytes32,uint8,uint16,uint64)" "$CHAIN_ID" "$TOKEN_2" 1 "$HASH_3" 2 1 "$OBS_B")"
echo "$S_R10"
LAST_BLK="$(echo "$S_R10" | cut -d'|' -f3)"

# Verify live final state on Anvil
C1="$(cast call --rpc-url "$RPC" "$REG" "getAssessmentCount(uint64,address)(uint32)" "$CHAIN_ID" "$TOKEN_1")"
C2="$(cast call --rpc-url "$RPC" "$REG" "getAssessmentCount(uint64,address)(uint32)" "$CHAIN_ID" "$TOKEN_2")"
PAUSED="$(cast call --rpc-url "$RPC" "$REG" "paused()(bool)")"
ISA="$(cast call --rpc-url "$RPC" "$REG" "isPublisher(address)(bool)" "$ADDR_A")"
ISB="$(cast call --rpc-url "$RPC" "$REG" "isPublisher(address)(bool)" "$ADDR_B")"

DELTA=$((LAST_BLK - PAUSE_BLK))
INCL=$((DELTA + 1))
echo "SUMMARY: incident_txs=3 response_txs=10 total_txs=13 pause_block=${PAUSE_BLK} last_republish_block=${LAST_BLK} block_delta=${DELTA} blocks_inclusive=${INCL} count_t1=${C1} count_t2=${C2} paused=${PAUSED} isPubA=${ISA} isPubB=${ISB}"
