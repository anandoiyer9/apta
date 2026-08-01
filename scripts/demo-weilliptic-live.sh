#!/usr/bin/env bash
set -euo pipefail

apta_repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

export WEILLIPTIC_ACCOUNT_FILE="${WEILLIPTIC_ACCOUNT_FILE:-/Users/anandr/Downloads/gaccount0.wc}"
export WEILLIPTIC_WALLET_FORMAT="${WEILLIPTIC_WALLET_FORMAT:-auto}"
export WEILLIPTIC_CEREBRUM_NAMESPACE="${WEILLIPTIC_CEREBRUM_NAMESPACE:-apta-mortgage}"
export WEILLIPTIC_STEP_AGENT_CONTRACT_ID="${WEILLIPTIC_STEP_AGENT_CONTRACT_ID:-aaaaaa7ww6b7cwikkb4xvrwc422dqbcnv6ghoox4qg26b7rqec7jztjmoe}"
export WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID="${WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID:-aaaaaa37gb2kcydvu3noq4kx7xkcl2afvogagun27agvckysosiy34ly7a}"
export WEILLIPTIC_TCRYPT_CONTRACT_ID="${WEILLIPTIC_TCRYPT_CONTRACT_ID:-aaaaaa4sbtjfclyddx2oopt4ei5pqfh32gbld55ghgfnn47eqpugolvg5u}"
export APP_BIND="${APP_BIND:-127.0.0.1:8311}"
export APP_CORS_ORIGINS="${APP_CORS_ORIGINS:-http://localhost:4311}"

cd "$apta_repo_dir"
exec cargo run -p rina-api
