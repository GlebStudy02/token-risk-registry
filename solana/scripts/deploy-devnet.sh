#!/usr/bin/env bash
set -euo pipefail

# Prepares, checks, or executes Solana devnet deployment of assessment_registry,
# initializes Registry with registryChainId=103, verifies live state (K10),
# writes deployments/solana-EtWTRABZaYq6iMfeYKouRu166VU2xqa1.json, and runs solana-verify.
#
# Safety: defaults to --check (read-only dry-run, sends NO transactions).
# Pass --execute ONLY after explicit author approval ("go").

MODE="check"
for arg in "$@"; do
  case "$arg" in
    --check|--dry-run) MODE="check" ;;
    --execute) MODE="execute" ;;
    *) echo "Unknown argument: $arg (use --check or --execute)" >&2; exit 1 ;;
  esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SOLANA_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_DIR="$(cd "$SOLANA_DIR/.." && pwd)"
IDL_PATH="$REPO_DIR/interfaces/solana/assessment_registry.json"
EXPECTED_GENESIS_PREFIX="EtWTRABZaYq6iMfeYKouRu166VU2xqa1"
OUT_PATH="$REPO_DIR/deployments/solana-${EXPECTED_GENESIS_PREFIX}.json"
CONTRACT_VERSION="registry-v1.0.0"
REGISTRY_CHAIN_ID="103"
LOG_DIR="$REPO_DIR/experiments/testnet-deploy"

if [[ -f "$REPO_DIR/.env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source "$REPO_DIR/.env"
  set +a
fi

RPC_URL="${SOLANA_DEVNET_RPC_URL:-https://api.devnet.solana.com}"
DEPLOYER_KP="${SOLANA_DEVNET_DEPLOYER_KEYPAIR:-}"
PAYER_KP="${SOLANA_DEVNET_PAYER_KEYPAIR:-$DEPLOYER_KP}"
PROGRAM_KP="${SOLANA_DEVNET_PROGRAM_KEYPAIR:-}"
ADMIN_PUBKEY="${SOLANA_DEVNET_ADMIN_PUBKEY:-}"
ADMIN_KP="${SOLANA_DEVNET_ADMIN_KEYPAIR:-}"

if [[ -z "$ADMIN_PUBKEY" && -n "$ADMIN_KP" && -f "$ADMIN_KP" ]]; then
  ADMIN_PUBKEY="$(solana-keygen pubkey "$ADMIN_KP")"
fi

if [[ ! -f "$IDL_PATH" ]]; then
  echo "IDL not found: $IDL_PATH" >&2
  exit 1
fi
IDL_SHA256="$(sha256sum "$IDL_PATH" | awk '{print $1}')"

if [[ -z "$DEPLOYER_KP" || ! -f "$DEPLOYER_KP" ]]; then
  echo "SOLANA_DEVNET_DEPLOYER_KEYPAIR must point to an existing keypair file outside the repo" >&2
  exit 1
fi
if [[ -z "$PAYER_KP" || ! -f "$PAYER_KP" ]]; then
  echo "SOLANA_DEVNET_PAYER_KEYPAIR must point to an existing keypair file outside the repo" >&2
  exit 1
fi
if [[ -z "$PROGRAM_KP" || ! -f "$PROGRAM_KP" ]]; then
  echo "SOLANA_DEVNET_PROGRAM_KEYPAIR must point to an existing keypair file outside the repo" >&2
  exit 1
fi
if [[ -z "$ADMIN_PUBKEY" ]]; then
  echo "SOLANA_DEVNET_ADMIN_PUBKEY (or SOLANA_DEVNET_ADMIN_KEYPAIR) must be set" >&2
  exit 1
fi

DEPLOYER_PUB="$(solana-keygen pubkey "$DEPLOYER_KP")"
PAYER_PUB="$(solana-keygen pubkey "$PAYER_KP")"
PROGRAM_ID="$(solana-keygen pubkey "$PROGRAM_KP")"

GENESIS_HASH="$(curl -sSf -m 15 -X POST "$RPC_URL" -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"getGenesisHash"}' | jq -r '.result')"
if [[ "${GENESIS_HASH:0:32}" != "$EXPECTED_GENESIS_PREFIX" ]]; then
  echo "Refusing: genesisHash=$GENESIS_HASH does not match Solana devnet prefix $EXPECTED_GENESIS_PREFIX" >&2
  exit 1
fi

DEPLOYER_BAL="$(solana balance "$DEPLOYER_PUB" --url "$RPC_URL")"
PAYER_BAL="$(solana balance "$PAYER_PUB" --url "$RPC_URL")"
PROG_ACC_VAL="$(curl -sSf -m 15 -X POST "$RPC_URL" -H "Content-Type: application/json" \
  -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getAccountInfo\",\"params\":[\"${PROGRAM_ID}\",{\"encoding\":\"base64\"}]}" \
  | jq -r '.result.value')"

echo "=== Solana devnet pre-flight ($MODE) ==="
echo "rpc_url=$RPC_URL"
echo "genesis_hash=$GENESIS_HASH"
echo "registry_chain_id=$REGISTRY_CHAIN_ID"
echo "program_id=$PROGRAM_ID"
echo "program_already_on_chain=$( [[ "$PROG_ACC_VAL" == "null" ]] && echo false || echo true )"
echo "deployer=$DEPLOYER_PUB ($DEPLOYER_BAL)"
echo "payer=$PAYER_PUB ($PAYER_BAL)"
echo "initial_admin=$ADMIN_PUBKEY"
echo "idl_sha256=$IDL_SHA256"
echo "solana_verify=$(solana-verify --version 2>/dev/null || echo missing)"
echo "target_deployment_file=$OUT_PATH"

if [[ "$MODE" == "check" ]]; then
  echo "Dry-run complete. No transactions sent."
  exit 0
fi

mkdir -p "$LOG_DIR"
cd "$SOLANA_DIR"

# 1. Reproducible build via solana-verify (or fallback to anchor build if needed)
echo "=== Building verifiable binary ==="
mkdir -p target/deploy
cp "$PROGRAM_KP" target/deploy/assessment_registry-keypair.json
if command -v solana-verify >/dev/null 2>&1; then
  solana-verify build --library-name assessment_registry 2>&1 | tee "$LOG_DIR/solana-verify-build.txt"
else
  anchor build --no-idl
fi

SO_PATH="$SOLANA_DIR/target/deploy/assessment_registry.so"
EXEC_HASH="$(solana-verify get-executable-hash "$SO_PATH")"
echo "executable_hash=$EXEC_HASH" | tee "$LOG_DIR/executable-hash.txt"

# 2. Deploy via anchor program deploy (same flow as localnet)
echo "=== Deploying assessment_registry to devnet ==="
DEPLOY_OUT="$(anchor program deploy "$SO_PATH" \
  --program-name assessment_registry \
  --program-keypair "$PROGRAM_KP" \
  --provider.cluster "$RPC_URL" \
  --provider.wallet "$DEPLOYER_KP" 2>&1 | tee "$LOG_DIR/anchor-program-deploy-devnet.txt")"

DEPLOY_TX="$(echo "$DEPLOY_OUT" | grep -Eo 'Signature: [1-9A-HJ-NP-Za-km-z]+' | awk '{print $2}' | tail -n 1 || true)"
DEPLOY_SLOT=""
if [[ -n "$DEPLOY_TX" ]]; then
  DEPLOY_SLOT="$(curl -sSf -X POST "$RPC_URL" -H "Content-Type: application/json" \
    -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getTransaction\",\"params\":[\"${DEPLOY_TX}\",{\"encoding\":\"json\",\"maxSupportedTransactionVersion\":0,\"commitment\":\"confirmed\"}]}" \
    | jq -r '.result.slot // empty')"
fi

# 3. Immediately initialize Registry (chain_id = 103) and verify live on-chain state (K10)
echo "=== Initializing Registry (chain_id=103) & verifying live state ==="
INIT_OUT="$(SOLANA_RPC_URL="$RPC_URL" \
  SOLANA_WALLET_PATH="$DEPLOYER_KP" \
  SOLANA_PAYER_PATH="$PAYER_KP" \
  INITIAL_ADMIN="$ADMIN_PUBKEY" \
  REGISTRY_CHAIN_ID="$REGISTRY_CHAIN_ID" \
  cargo test --test test_deploy_localnet -- --ignored --nocapture 2>&1 | tee "$LOG_DIR/deploy-init-devnet.txt")"

INIT_SIG="$(echo "$INIT_OUT" | grep -E '^DEPLOY_INIT_SIG=' | cut -d= -f2)"
CONFIG_PDA="$(echo "$INIT_OUT" | grep -E '^DEPLOY_CONFIG_PDA=' | cut -d= -f2)"
EVENT_AUTH="$(echo "$INIT_OUT" | grep -E '^DEPLOY_EVENT_AUTHORITY=' | cut -d= -f2)"

if [[ -z "$DEPLOY_TX" ]]; then
  DEPLOY_TX="$INIT_SIG"
fi
if [[ -z "$DEPLOY_SLOT" ]]; then
  DEPLOY_SLOT="$(curl -sSf -X POST "$RPC_URL" -H "Content-Type: application/json" \
    -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getTransaction\",\"params\":[\"${DEPLOY_TX}\",{\"encoding\":\"json\",\"maxSupportedTransactionVersion\":0,\"commitment\":\"confirmed\"}]}" \
    | jq -r '.result.slot // empty')"
fi

# 4. Write deployments/solana-EtWTRABZaYq6iMfeYKouRu166VU2xqa1.json strictly per interfaces/deployment-file.md
mkdir -p "$REPO_DIR/deployments"
jq -n \
  --arg format "spectre.registry-deployment/1" \
  --arg chain "solana:${EXPECTED_GENESIS_PREFIX}" \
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

# 5. Verify on-chain binary hash via solana-verify
echo "=== Verifying on-chain program hash via solana-verify ==="
ONCHAIN_HASH="$(solana-verify get-program-hash -u "$RPC_URL" "$PROGRAM_ID")"
echo "onchain_hash=$ONCHAIN_HASH" | tee -a "$LOG_DIR/executable-hash.txt"
if [[ "$ONCHAIN_HASH" != "$EXEC_HASH" ]]; then
  echo "WARNING: on-chain hash $ONCHAIN_HASH != executable hash $EXEC_HASH" >&2
  exit 1
fi

echo "Devnet deployment + live state verification + solana-verify hash check complete: $OUT_PATH"
echo "To publish remote verifiable build PDA from GitHub repo:"
echo "  solana-verify verify-from-repo -u $RPC_URL --program-id $PROGRAM_ID --mount-path solana --library-name assessment_registry https://github.com/GlebStudy02/token-risk-registry"
