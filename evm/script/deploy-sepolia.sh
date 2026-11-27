#!/usr/bin/env bash
set -euo pipefail

# Prepares, checks, or executes Sepolia deployment of AssessmentRegistry using evm/script/deploy.sh,
# writes deployments/eip155-11155111.json, verifies live state (K10), and verifies source on Sourcify.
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
EVM_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_DIR="$(cd "$EVM_DIR/.." && pwd)"
ABI_PATH="$REPO_DIR/interfaces/evm/AssessmentRegistry.abi.json"
OUT_PATH="$REPO_DIR/deployments/eip155-11155111.json"

if [[ -f "$REPO_DIR/.env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source "$REPO_DIR/.env"
  set +a
fi

SEPOLIA_RPC_URL="${SEPOLIA_RPC_URL:-}"
SEPOLIA_DEPLOYER_ACCOUNT="${SEPOLIA_DEPLOYER_ACCOUNT:-sepolia-deployer}"
SEPOLIA_ADMIN_ADDRESS="${SEPOLIA_ADMIN_ADDRESS:-}"
SEPOLIA_KEYSTORE_PASSWORD_FILE="${SEPOLIA_KEYSTORE_PASSWORD_FILE:-}"

if [[ ! -f "$ABI_PATH" ]]; then
  echo "ABI not found: $ABI_PATH" >&2
  exit 1
fi
ABI_SHA256="$(sha256sum "$ABI_PATH" | awk '{print $1}')"

PASS_ARGS=()
if [[ -n "$SEPOLIA_KEYSTORE_PASSWORD_FILE" ]]; then
  PASS_ARGS=(--password-file "$SEPOLIA_KEYSTORE_PASSWORD_FILE")
fi

DEPLOYER_ADDR="$(cast wallet address --account "$SEPOLIA_DEPLOYER_ACCOUNT" "${PASS_ARGS[@]}")"
if [[ -z "$SEPOLIA_ADMIN_ADDRESS" && -n "${SEPOLIA_ADMIN_ACCOUNT:-}" ]]; then
  SEPOLIA_ADMIN_ADDRESS="$(cast wallet address --account "$SEPOLIA_ADMIN_ACCOUNT" "${PASS_ARGS[@]}")"
fi
if [[ -z "$SEPOLIA_ADMIN_ADDRESS" ]]; then
  echo "SEPOLIA_ADMIN_ADDRESS (or SEPOLIA_ADMIN_ACCOUNT) must be set" >&2
  exit 1
fi

echo "=== Sepolia pre-flight ($MODE) ==="
echo "deployer_account=$SEPOLIA_DEPLOYER_ACCOUNT"
echo "deployer_address=$DEPLOYER_ADDR"
echo "initial_admin=$SEPOLIA_ADMIN_ADDRESS"
echo "abi_sha256=$ABI_SHA256"
echo "target_deployment_file=$OUT_PATH"

if [[ -z "$SEPOLIA_RPC_URL" ]]; then
  if [[ "$MODE" == "execute" ]]; then
    echo "SEPOLIA_RPC_URL must be set for --execute" >&2
    exit 1
  fi
  echo "SEPOLIA_RPC_URL is empty; skipping live RPC read-only check."
  exit 0
fi

CHAIN_ID="$(cast chain-id --rpc-url "$SEPOLIA_RPC_URL")"
if [[ "$CHAIN_ID" != "11155111" ]]; then
  echo "Refusing: RPC chainId=$CHAIN_ID, expected 11155111 (Sepolia)" >&2
  exit 1
fi

BAL_WEI="$(cast balance "$DEPLOYER_ADDR" --rpc-url "$SEPOLIA_RPC_URL")"
BAL_ETH="$(cast from-wei "$BAL_WEI")"
echo "chain_id=$CHAIN_ID"
echo "deployer_balance_eth=$BAL_ETH"

if [[ "$MODE" == "check" ]]; then
  cd "$EVM_DIR"
  echo "Running read-only forge script simulation (NO --broadcast)..."
  EXPECTED_CHAIN_ID=11155111 INITIAL_ADMIN="$SEPOLIA_ADMIN_ADDRESS" \
    forge script script/DeployAssessmentRegistry.s.sol:DeployAssessmentRegistry \
    --rpc-url "$SEPOLIA_RPC_URL" \
    --sender "$DEPLOYER_ADDR"
  echo "Dry-run complete. No transactions sent."
  exit 0
fi

if [[ "$BAL_WEI" == "0" ]]; then
  echo "Refusing --execute: deployer balance on Sepolia is 0 ETH" >&2
  exit 1
fi

# Execute deployment via the standard script (deploys, verifies live state K10, writes deployments/eip155-11155111.json)
RPC_URL="$SEPOLIA_RPC_URL" INITIAL_ADMIN="$SEPOLIA_ADMIN_ADDRESS" \
  "$SCRIPT_DIR/deploy.sh" --account "$SEPOLIA_DEPLOYER_ACCOUNT" "${PASS_ARGS[@]}"

# Validate deployment file schema strictly per interfaces/deployment-file.md
jq -e '
  .format == "spectre.registry-deployment/1" and
  .chain == "eip155:11155111" and
  .family == "evm" and
  .registryChainId == "11155111" and
  .implementation == null and
  (.registry | test("^0x[0-9a-fA-F]{40}$")) and
  (.deployTx | test("^0x[0-9a-fA-F]{64}$")) and
  (.deployBlock | test("^[0-9]+$")) and
  (.deployBlockHash | test("^0x[0-9a-fA-F]{64}$")) and
  (.abiSha256 == $sha)
' --arg sha "$ABI_SHA256" "$OUT_PATH" >/dev/null

REGISTRY_ADDR="$(jq -r '.registry' "$OUT_PATH")"
CONSTRUCTOR_ARGS="$(cast abi-encode "constructor(address)" "$SEPOLIA_ADMIN_ADDRESS")"

echo "=== Verifying source on Sourcify ==="
cd "$EVM_DIR"
forge verify-contract "$REGISTRY_ADDR" src/AssessmentRegistry.sol:AssessmentRegistry \
  --chain-id 11155111 \
  --verifier sourcify \
  --constructor-args "$CONSTRUCTOR_ARGS" \
  --watch

echo "Sepolia deployment + live state verification + Sourcify verification complete: $OUT_PATH"
