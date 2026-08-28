#!/usr/bin/env bash
set -euo pipefail

apta_repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

export WEILLIPTIC_ACCOUNT_FILE="${WEILLIPTIC_ACCOUNT_FILE:-/Users/anandr/Downloads/Vistara-Wallets/Manu-EngineeringDirector-Vistara.wc}"
export WEILLIPTIC_WALLET_FORMAT="${WEILLIPTIC_WALLET_FORMAT:-account_export}"
export WEILLIPTIC_CEREBRUM_NAMESPACE="${WEILLIPTIC_CEREBRUM_NAMESPACE:-apta-mortgage}"
: "${WEILLIPTIC_STEP_AGENT_CONTRACT_ID:?Set the freshly deployed Apta mortgage StepAgent contract ID}"
: "${WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID:?Set the freshly deployed Apta FlowRegistry contract ID}"
export APTA_HANDOFF_PROTECTION_MODE="${APTA_HANDOFF_PROTECTION_MODE:-secure_envelope}"
export APTA_ENVELOPE_MASTER_KEY_FILE="${APTA_ENVELOPE_MASTER_KEY_FILE:-/Users/anandr/Downloads/apta-secure-envelope.key}"
export DATABASE_URL="${DATABASE_URL:-postgres://anandr@127.0.0.1:5432/apta}"
export APP_BIND="${APP_BIND:-127.0.0.1:8311}"
export APP_CORS_ORIGINS="${APP_CORS_ORIGINS:-http://localhost:4311}"

if [[ ! -r "$WEILLIPTIC_ACCOUNT_FILE" ]]; then
  echo "The designated Weilliptic wallet is not readable: $WEILLIPTIC_ACCOUNT_FILE" >&2
  exit 2
fi

if [[ "$APTA_HANDOFF_PROTECTION_MODE" == "secure_envelope" && ! -r "$APTA_ENVELOPE_MASTER_KEY_FILE" ]]; then
  echo "The bank-controlled secure-envelope key is not readable: $APTA_ENVELOPE_MASTER_KEY_FILE" >&2
  exit 2
fi

cd "$apta_repo_dir"
exec cargo run -p apta-api
