#!/usr/bin/env bash
set -euo pipefail

# Starts Surfpool offline (no mainnet reads), deploys assessment_registry via `anchor program deploy`,
# immediately initializes Registry (chain_id=104), verifies live state (K10),
# and writes deployments/solana-localnet.json per interfaces/deployment-file.md.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SOLANA_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_DIR="$(cd "$SOLANA_DIR/.." && pwd)"
IDL_PATH="$REPO_DIR/interfaces/solana/assessment_registry.json"
OUT_PATH="$REPO_DIR/deployments/solana-localnet.json"
LOG_DIR="$REPO_DIR/experiments/solana-v1"
CONTRACT_VERSION="registry-v1.0.0"
REGISTRY_CHAIN_ID="${REGISTRY_CHAIN_ID:-104}"
PORT="${SURFPOOL_PORT:-8899}"
WS_PORT="${SURFPOOL_WS_PORT:-8900}"
RPC_URL="${SOLANA_RPC_URL:-http://127.0.0.1:${PORT}}"

mkdir -p "$REPO_DIR/deployments" "$LOG_DIR"

if [[ ! -f "$IDL_PATH" ]]; then
  echo "IDL not found at $IDL_PATH" >&2
  exit 1
fi

cd "$SOLANA_DIR"
# Ensure program keypair exists in target/deploy (copied from outside repo)
if [[ ! -f target/deploy/assessment_registry-keypair.json && -f "$HOME/.config/solana/assessment_registry-local-keypair.json" ]]; then
  mkdir -p target/deploy
  cp "$HOME/.config/solana/assessment_registry-local-keypair.json" target/deploy/assessment_registry-keypair.json
fi

# Start Surfpool in offline mode if not already running
STARTED_SURFPOOL=0
if ! curl -sSf -X POST "$RPC_URL" -H "Content-Type: application/json" -d '{"jsonrpc":"2.0","id":1,"method":"getHealth"}' >/dev/null 2>&1; then
  surfpool start --offline --no-tui --no-deploy --port "$PORT" --ws-port "$WS_PORT" --no-studio > "$LOG_DIR/surfpool-deploy.log" 2>&1 &
  SURF_PID=$!
  STARTED_SURFPOOL=1
  trap 'if [[ "$STARTED_SURFPOOL" == "1" ]]; then kill "$SURF_PID" 2>/dev/null || true; wait "$SURF_PID" 2>/dev/null || true; fi' EXIT
  for _ in $(seq 1 25); do
    if curl -sSf -X POST "$RPC_URL" -H "Content-Type: application/json" -d '{"jsonrpc":"2.0","id":1,"method":"getHealth"}' >/dev/null 2>&1; then
      break
    fi
    sleep 0.5
  done
fi

GENESIS_HASH="$(curl -sSf -X POST "$RPC_URL" -H "Content-Type: application/json" -d '{"jsonrpc":"2.0","id":1,"method":"getGenesisHash"}' | jq -r '.result')"
if [[ -z "$GENESIS_HASH" || "$GENESIS_HASH" == "null" ]]; then
  echo "Failed to fetch genesisHash from $RPC_URL" >&2
  exit 1
fi

DEPLOY_OUT="$(anchor program deploy --provider.cluster "$RPC_URL" 2>&1 | tee "$LOG_DIR/anchor-program-deploy.txt")"
PROGRAM_ID="$(echo "$DEPLOY_OUT" | grep -Eo 'Program Id: [1-9A-HJ-NP-Za-km-z]+' | head -n 1 | awk '{print $3}' || true)"
if [[ -z "$PROGRAM_ID" ]]; then
  PROGRAM_ID="$(grep -E '^assessment_registry\s*=' Anchor.toml | sed -E 's/.*"([^"]+)".*/\1/')"
fi
DEPLOY_TX="$(echo "$DEPLOY_OUT" | grep -Eo 'Signature: [1-9A-HJ-NP-Za-km-z]+' | tail -n 1 | awk '{print $2}' || true)"

# Query deploy slot from program deploy tx (or getSlot if signature wasn't printed by CLI)
if [[ -n "$DEPLOY_TX" ]]; then
  DEPLOY_SLOT="$(curl -sSf -X POST "$RPC_URL" -H "Content-Type: application/json" \
    -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getTransaction\",\"params\":[\"${DEPLOY_TX}\",{\"encoding\":\"json\",\"maxSupportedTransactionVersion\":0,\"commitment\":\"confirmed\"}]}" \
    | jq -r '.result.slot // empty')"
fi

# Immediately initialize Registry and verify live on-chain state
INIT_OUT="$(SOLANA_RPC_URL="$RPC_URL" REGISTRY_CHAIN_ID="$REGISTRY_CHAIN_ID" \
  cargo test --test test_deploy_localnet -- --ignored --nocapture 2>&1 | tee "$LOG_DIR/deploy-init.txt")"

INIT_SIG="$(echo "$INIT_OUT" | grep -E '^DEPLOY_INIT_SIG=' | cut -d= -f2)"
CONFIG_PDA="$(echo "$INIT_OUT" | grep -E '^DEPLOY_CONFIG_PDA=' | cut -d= -f2)"
EVENT_AUTH="$(echo "$INIT_OUT" | grep -E '^DEPLOY_EVENT_AUTHORITY=' | cut -d= -f2)"

if [[ -z "$DEPLOY_TX" ]]; then
  DEPLOY_TX="$INIT_SIG"
fi
if [[ -z "${DEPLOY_SLOT:-}" ]]; then
  DEPLOY_SLOT="$(curl -sSf -X POST "$RPC_URL" -H "Content-Type: application/json" \
    -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getTransaction\",\"params\":[\"${DEPLOY_TX}\",{\"encoding\":\"json\",\"maxSupportedTransactionVersion\":0,\"commitment\":\"confirmed\"}]}" \
    | jq -r '.result.slot // empty')"
fi
if [[ -z "${DEPLOY_SLOT:-}" ]]; then
  DEPLOY_SLOT="$(curl -sSf -X POST "$RPC_URL" -H "Content-Type: application/json" -d '{"jsonrpc":"2.0","id":1,"method":"getSlot"}' | jq -r '.result')"
fi

IDL_SHA256="$(sha256sum "$IDL_PATH" | awk '{print $1}')"

jq -n \
  --arg format "spectre.registry-deployment/1" \
  --arg chain "solana:localnet" \
  --arg family "solana" \
  --arg registryChainId "${REGISTRY_CHAIN_ID}" \
  --arg genesisHash "${GENESIS_HASH}" \
  --arg programId "${PROGRAM_ID}" \
  --arg configPda "${CONFIG_PDA}" \
  --arg eventAuthority "${EVENT_AUTH}" \
  --arg deployTx "${DEPLOY_TX}" \
  --arg deploySlot "${DEPLOY_SLOT}" \
  --arg idlSha256 "${IDL_SHA256}" \
  --arg contractVersion "${CONTRACT_VERSION}" \
  '{
    format: $format,
    chain: $chain,
    family: $family,
    registryChainId: $registryChainId,
    genesisHash: $genesisHash,
    programId: $programId,
    configPda: $configPda,
    eventAuthority: $eventAuthority,
    deployTx: $deployTx,
    deploySlot: $deploySlot,
    idlSha256: $idlSha256,
    contractVersion: $contractVersion
  }' > "$OUT_PATH"

echo "Wrote $OUT_PATH"
cat "$OUT_PATH"
