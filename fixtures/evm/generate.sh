#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
EVM_DIR="$REPO_DIR/evm"
PORT="${ANVIL_PORT:-18546}"
RPC_URL="http://127.0.0.1:${PORT}"

# Standard Anvil deterministic test accounts (public dev keys, NEVER used on public nets)
PK_ADMIN="0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80"
ADDR_ADMIN="0xf39fd6e51aad88f6f4ce6ab8827279cfffb92266"

PK_PUB1="0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d"
ADDR_PUB1="0x70997970c51812dc3a010c7d01b50e0d17dc79c8"

PK_NEXT_ADMIN="0x5de4111afa1a4b94908f83103eb1f1706367c2e68ca870fc3fb9a804cdab365a"
ADDR_NEXT_ADMIN="0x3c44cdddb6a900fa2b585dd299e03d12fa4293bc"

PK_STRANGER="0x7c852118294e51e653712a81e05800f419141751be58f605c371e15141b007a6"
ADDR_STRANGER="0x90f79bf6eb2c4f870365e785982e1f101e93b906"

TOKEN_A="0x000000000000000000000000000000000000a001"
HASH_1="0x1111111111111111111111111111111111111111111111111111111111111111"
HASH_2="0x2222222222222222222222222222222222222222222222222222222222222222"
HASH_FAKE="0xdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef"
CHAIN_ID="31337"

anvil --port "$PORT" --hardfork osaka --silent &
ANVIL_PID=$!
trap 'kill "$ANVIL_PID" 2>/dev/null || true; wait "$ANVIL_PID" 2>/dev/null || true' EXIT

for _ in $(seq 1 20); do
  if cast chain-id --rpc-url "$RPC_URL" >/dev/null 2>&1; then
    break
  fi
  sleep 0.25
done

# Deploy AssessmentRegistry using standard deploy script (updates deployments/eip155-31337.json)
RPC_URL="$RPC_URL" INITIAL_ADMIN="$ADDR_ADMIN" "$EVM_DIR/script/deploy.sh" --private-key "$PK_ADMIN"
REGISTRY="$(jq -r '.registry' "$REPO_DIR/deployments/eip155-31337.json")"
echo "Registry deployed at $REGISTRY"

record_fixture() {
  local case_name="$1"
  local tx_json="$2"
  local accept="$3"
  local reject_reason="$4"
  local events_json="$5"

  local tx_hash block_hex block_dec block_hash
  tx_hash="$(echo "$tx_json" | jq -r '.transactionHash')"
  block_hex="$(echo "$tx_json" | jq -r '.blockNumber')"
  block_dec="$(cast to-dec "$block_hex")"
  block_hash="$(echo "$tx_json" | jq -r '.blockHash')"

  # Raw eth_getBlockReceipts RPC response
  curl -sSf -X POST "$RPC_URL" \
    -H "Content-Type: application/json" \
    -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"eth_getBlockReceipts\",\"params\":[\"${block_hex}\"]}" \
    | jq '.' > "$SCRIPT_DIR/${case_name}.receipts.json"

  # Expected output derived strictly from inputs sent by this script
  jq -n \
    --arg case "$case_name" \
    --arg chain "eip155:${CHAIN_ID}" \
    --arg registry "$REGISTRY" \
    --arg txHash "$tx_hash" \
    --arg blockNumber "$block_dec" \
    --arg blockHash "$block_hash" \
    --argjson accept "$accept" \
    --argjson rejectReason "$reject_reason" \
    --argjson expectedEvents "$events_json" \
    '{
      case: $case,
      chain: $chain,
      registry: $registry,
      txHash: $txHash,
      blockNumber: $blockNumber,
      blockHash: $blockHash,
      accept: $accept,
      rejectReason: $rejectReason,
      expectedEvents: $expectedEvents
    }' > "$SCRIPT_DIR/${case_name}.expected.json"

  echo "Recorded $case_name (block $block_dec, tx $tx_hash)"
}

# 01. O4: Add publisher
TX01="$(cast send "$REGISTRY" "addPublisher(address)" "$ADDR_PUB1" --rpc-url "$RPC_URL" --private-key "$PK_ADMIN" --json)"
record_fixture "01-add-publisher" "$TX01" true null \
  "[{\"name\":\"PublisherAdded\",\"args\":{\"publisher\":\"${ADDR_PUB1}\"}}]"

# 02. O2: Publish first assessment for tokenA (index 0)
OBS1="1"
TX02="$(cast send "$REGISTRY" "publish(uint64,address,uint32,bytes32,uint8,uint16,uint64)" \
  "$CHAIN_ID" "$TOKEN_A" 0 "$HASH_1" 2 1 "$OBS1" --rpc-url "$RPC_URL" --private-key "$PK_PUB1" --json)"
record_fixture "02-publish-first" "$TX02" true null \
  "[{\"name\":\"AssessmentPublished\",\"args\":{\"chainId\":\"${CHAIN_ID}\",\"token\":\"${TOKEN_A}\",\"index\":0,\"reportHash\":\"${HASH_1}\",\"riskLevel\":2,\"methodVersion\":1,\"observedBlock\":\"${OBS1}\",\"publisher\":\"${ADDR_PUB1}\"}}]"

# 03. O2: Publish second assessment for tokenA with existing history (index 1)
OBS2="2"
TX03="$(cast send "$REGISTRY" "publish(uint64,address,uint32,bytes32,uint8,uint16,uint64)" \
  "$CHAIN_ID" "$TOKEN_A" 1 "$HASH_2" 4 2 "$OBS2" --rpc-url "$RPC_URL" --private-key "$PK_PUB1" --json)"
record_fixture "03-publish-history" "$TX03" true null \
  "[{\"name\":\"AssessmentPublished\",\"args\":{\"chainId\":\"${CHAIN_ID}\",\"token\":\"${TOKEN_A}\",\"index\":1,\"reportHash\":\"${HASH_2}\",\"riskLevel\":4,\"methodVersion\":2,\"observedBlock\":\"${OBS2}\",\"publisher\":\"${ADDR_PUB1}\"}}]"

# 04. O3: Revoke by publisher (index 0, reason 1 = SourceDataError)
TX04="$(cast send "$REGISTRY" "revoke(uint64,address,uint32,uint8)" \
  "$CHAIN_ID" "$TOKEN_A" 0 1 --rpc-url "$RPC_URL" --private-key "$PK_PUB1" --json)"
record_fixture "04-revoke-by-publisher" "$TX04" true null \
  "[{\"name\":\"AssessmentRevoked\",\"args\":{\"chainId\":\"${CHAIN_ID}\",\"token\":\"${TOKEN_A}\",\"index\":0,\"reason\":1,\"revoker\":\"${ADDR_PUB1}\"}}]"

# 05. O6: Pause
TX05="$(cast send "$REGISTRY" "pause()" --rpc-url "$RPC_URL" --private-key "$PK_ADMIN" --json)"
record_fixture "05-pause" "$TX05" true null \
  "[{\"name\":\"Paused\",\"args\":{\"account\":\"${ADDR_ADMIN}\"}}]"

# 06. O3: Revoke by admin (while paused, index 1, reason 3 = PublisherKeyCompromise)
TX06="$(cast send "$REGISTRY" "revoke(uint64,address,uint32,uint8)" \
  "$CHAIN_ID" "$TOKEN_A" 1 3 --rpc-url "$RPC_URL" --private-key "$PK_ADMIN" --json)"
record_fixture "06-revoke-by-admin" "$TX06" true null \
  "[{\"name\":\"AssessmentRevoked\",\"args\":{\"chainId\":\"${CHAIN_ID}\",\"token\":\"${TOKEN_A}\",\"index\":1,\"reason\":3,\"revoker\":\"${ADDR_ADMIN}\"}}]"

# 07. O7: Unpause
TX07="$(cast send "$REGISTRY" "unpause()" --rpc-url "$RPC_URL" --private-key "$PK_ADMIN" --json)"
record_fixture "07-unpause" "$TX07" true null \
  "[{\"name\":\"Unpaused\",\"args\":{\"account\":\"${ADDR_ADMIN}\"}}]"

# 08. O5: Remove publisher
TX08="$(cast send "$REGISTRY" "removePublisher(address)" "$ADDR_PUB1" --rpc-url "$RPC_URL" --private-key "$PK_ADMIN" --json)"
record_fixture "08-remove-publisher" "$TX08" true null \
  "[{\"name\":\"PublisherRemoved\",\"args\":{\"publisher\":\"${ADDR_PUB1}\"}}]"

# 09. O8: Transfer ownership (propose successor)
TX09="$(cast send "$REGISTRY" "transferOwnership(address)" "$ADDR_NEXT_ADMIN" --rpc-url "$RPC_URL" --private-key "$PK_ADMIN" --json)"
record_fixture "09-transfer-ownership" "$TX09" true null \
  "[{\"name\":\"OwnershipTransferStarted\",\"args\":{\"previousOwner\":\"${ADDR_ADMIN}\",\"newOwner\":\"${ADDR_NEXT_ADMIN}\"}}]"

# 10. O9: Accept ownership
TX10="$(cast send "$REGISTRY" "acceptOwnership()" --rpc-url "$RPC_URL" --private-key "$PK_NEXT_ADMIN" --json)"
record_fixture "10-accept-ownership" "$TX10" true null \
  "[{\"name\":\"OwnershipTransferred\",\"args\":{\"previousOwner\":\"${ADDR_ADMIN}\",\"newOwner\":\"${ADDR_NEXT_ADMIN}\"}}]"

# 11. Reject case 1: AssessmentPublished emitted by decoy contract (wrong emitter)
DECOY_BIN="0x$(solc --bin --optimize --evm-version osaka "$SCRIPT_DIR/decoy/DecoyEmitter.sol" | tail -n 1)"
DECOY_TX="$(cast send --rpc-url "$RPC_URL" --private-key "$PK_STRANGER" --json --create "$DECOY_BIN")"
DECOY_ADDR="$(echo "$DECOY_TX" | jq -r '.contractAddress')"
echo "DecoyEmitter deployed at $DECOY_ADDR"

TX11="$(cast send "$DECOY_ADDR" "emitFake(uint64,address,uint32,bytes32,uint8,uint16,uint64,address)" \
  "$CHAIN_ID" "$TOKEN_A" 2 "$HASH_FAKE" 1 1 5 "$ADDR_STRANGER" --rpc-url "$RPC_URL" --private-key "$PK_STRANGER" --json)"
record_fixture "11-reject-wrong-emitter" "$TX11" false '"wrong_emitter"' "[]"

# 12. Reject case 2: Failed (reverted) transaction to AssessmentRegistry (removed pub1 tries to publish)
set +e
TX12_RAW="$(cast send "$REGISTRY" "publish(uint64,address,uint32,bytes32,uint8,uint16,uint64)" \
  "$CHAIN_ID" "$TOKEN_A" 2 "$HASH_FAKE" 1 1 5 --gas-limit 150000 --rpc-url "$RPC_URL" --private-key "$PK_PUB1" --json 2>&1)"
set -e
# Extract txHash from cast output or latest block if cast returned non-zero with receipt JSON
if echo "$TX12_RAW" | jq -e '.transactionHash' >/dev/null 2>&1; then
  TX12="$TX12_RAW"
else
  LATEST_BLK="$(cast block latest --rpc-url "$RPC_URL" --json)"
  TX12_HASH="$(echo "$LATEST_BLK" | jq -r '.transactions[0]')"
  TX12="$(cast receipt "$TX12_HASH" --rpc-url "$RPC_URL" --json)"
fi
TX12_STATUS="$(echo "$TX12" | jq -r '.status')"
if [[ "$TX12_STATUS" != "0x0" ]]; then
  echo "Expected reverted tx (status 0x0), got $TX12_STATUS" >&2
  exit 1
fi
record_fixture "12-reject-reverted-tx" "$TX12" false '"reverted_transaction"' "[]"

echo "All 12 EVM fixtures generated successfully."
