#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
SOLANA_DIR="$REPO_DIR/solana"
DECOY_DIR="$SCRIPT_DIR/decoy"
GEN_DIR="$SCRIPT_DIR/generator"
PORT="${SURFPOOL_PORT:-18899}"
WS_PORT="${SURFPOOL_WS_PORT:-18900}"
RPC_URL="http://127.0.0.1:${PORT}"

# 1. Build assessment_registry (if needed) and decoy_emitter SBF binaries
cd "$SOLANA_DIR"
if [[ ! -f target/deploy/assessment_registry.so ]]; then
  if [[ -f "$HOME/.config/solana/assessment_registry-local-keypair.json" ]]; then
    mkdir -p target/deploy
    cp "$HOME/.config/solana/assessment_registry-local-keypair.json" target/deploy/assessment_registry-keypair.json
  fi
  anchor build --no-idl
fi

cd "$DECOY_DIR"
cargo build-sbf --manifest-path "$DECOY_DIR/Cargo.toml" --sbf-out-dir "$DECOY_DIR/target/deploy"

# 2. Start offline Surfpool
cd /tmp
surfpool start --offline --no-tui --no-deploy --port "$PORT" --ws-port "$WS_PORT" --no-studio > /tmp/surfpool-fixtures.log 2>&1 &
SURF_PID=$!
trap 'kill "$SURF_PID" 2>/dev/null || true; wait "$SURF_PID" 2>/dev/null || true' EXIT

for _ in $(seq 1 25); do
  if curl -sSf -X POST "$RPC_URL" -H "Content-Type: application/json" -d '{"jsonrpc":"2.0","id":1,"method":"getHealth"}' >/dev/null 2>&1; then
    break
  fi
  sleep 0.5
done

# 3. Deploy & initialize assessment_registry using standard localnet script (updates deployments/solana-localnet.json)
SOLANA_RPC_URL="$RPC_URL" SURFPOOL_PORT="$PORT" SURFPOOL_WS_PORT="$WS_PORT" \
  "$SOLANA_DIR/scripts/deploy-localnet.sh"

# 4. Deploy decoy_emitter program
solana program deploy "$DECOY_DIR/target/deploy/decoy_emitter.so" \
  --program-id "$HOME/.config/solana/decoy-emitter-keypair.json" \
  --url "$RPC_URL" \
  --keypair "$HOME/.config/solana/id.json"

# 5. Execute all 13 transactions and save fixtures
cd "$GEN_DIR"
SOLANA_RPC_URL="$RPC_URL" FIXTURES_OUT_DIR="$SCRIPT_DIR" cargo run

echo "Solana fixture generation complete."
