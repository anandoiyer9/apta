#!/usr/bin/env bash
set -euo pipefail

apta_repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

export WEILLIPTIC_ACCOUNT_FILE="${WEILLIPTIC_ACCOUNT_FILE:-/Users/anandr/Downloads/gaccount0.wc}"
export WEILLIPTIC_WALLET_FORMAT="${WEILLIPTIC_WALLET_FORMAT:-auto}"
export WEILLIPTIC_CEREBRUM_NAMESPACE="${WEILLIPTIC_CEREBRUM_NAMESPACE:-apta-mortgage}"
export WEILLIPTIC_STEP_AGENT_CONTRACT_ID="${WEILLIPTIC_STEP_AGENT_CONTRACT_ID:-aaaaaa4pk6ip5ksrpcefo2ul2kriolx4nlyb4bckbfwful2g6viinlxvua}"
export WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID="${WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID:-aaaaaaycxwcvoulggddmbyhiosqtz2gosagjbqkw6dml73ker7bcanxidm}"
export WEILLIPTIC_TCRYPT_CONTRACT_ID="${WEILLIPTIC_TCRYPT_CONTRACT_ID:-aaaaaa6l3gfeyp43iqr5yb733v3iwar4pomxpiecpeoafcpkkieuhl75xy}"
export APP_BIND="${APP_BIND:-127.0.0.1:8311}"
export APP_CORS_ORIGINS="${APP_CORS_ORIGINS:-http://localhost:4311}"

cd "$apta_repo_dir"
exec cargo run -p rina-api
