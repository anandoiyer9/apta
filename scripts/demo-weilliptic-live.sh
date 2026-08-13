#!/usr/bin/env bash
set -euo pipefail

apta_repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

export WEILLIPTIC_ACCOUNT_FILE="${WEILLIPTIC_ACCOUNT_FILE:-/Users/anandr/Downloads/gaccount0.wc}"
export WEILLIPTIC_WALLET_FORMAT="${WEILLIPTIC_WALLET_FORMAT:-auto}"
export WEILLIPTIC_CEREBRUM_NAMESPACE="${WEILLIPTIC_CEREBRUM_NAMESPACE:-apta-mortgage}"
export WEILLIPTIC_STEP_AGENT_CONTRACT_ID="${WEILLIPTIC_STEP_AGENT_CONTRACT_ID:-aaaaaaywosxbixznqnzhdf5brbkvy3d4w3s6m7bqmb5ctxr6tvozgwpetm}"
export WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID="${WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID:-aaaaaays4sxkkw5uyaggxyh5v43rfkfywmxmeb6s5hh55kk5gf3pfel72y}"
export APP_BIND="${APP_BIND:-127.0.0.1:8311}"
export APP_CORS_ORIGINS="${APP_CORS_ORIGINS:-http://localhost:4311}"

if [[ ! -r "$WEILLIPTIC_ACCOUNT_FILE" ]]; then
  echo "The Weilliptic account export is not readable: $WEILLIPTIC_ACCOUNT_FILE" >&2
  exit 2
fi

if [[ -z "${WEILLIPTIC_TCRYPT_CONTRACT_ID:-}" ]]; then
  echo "TCrypt is not configured. Set WEILLIPTIC_TCRYPT_CONTRACT_ID to the active platform contract before a full proof run." >&2
fi

cd "$apta_repo_dir"
exec cargo run -p apta-api
