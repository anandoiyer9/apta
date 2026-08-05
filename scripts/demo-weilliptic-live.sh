#!/usr/bin/env bash
set -euo pipefail

apta_repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

export WEILLIPTIC_ACCOUNT_FILE="${WEILLIPTIC_ACCOUNT_FILE:-/Users/anandr/Downloads/gaccount0.wc}"
export WEILLIPTIC_WALLET_FORMAT="${WEILLIPTIC_WALLET_FORMAT:-auto}"
export WEILLIPTIC_CEREBRUM_NAMESPACE="${WEILLIPTIC_CEREBRUM_NAMESPACE:-apta-mortgage}"
export WEILLIPTIC_STEP_AGENT_CONTRACT_ID="${WEILLIPTIC_STEP_AGENT_CONTRACT_ID:-aaaaaazpuwpposoe3dglhxa7ql4afj2fify6scbbolxvedm3ve2htgnafu}"
export WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID="${WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID:-aaaaaa5zf7gnqm3lu5pgvd6q5zlmm5kv6jyg4vvxmuxbpdme4hcayr6dzy}"
# The August 5 network restart has not yet restored the platform TCrypt applet.
# Require its current public ID explicitly instead of silently using a dead address.
export WEILLIPTIC_TCRYPT_CONTRACT_ID="${WEILLIPTIC_TCRYPT_CONTRACT_ID:-}"
export APP_BIND="${APP_BIND:-127.0.0.1:8311}"
export APP_CORS_ORIGINS="${APP_CORS_ORIGINS:-http://localhost:4311}"

cd "$apta_repo_dir"
exec cargo run -p rina-api
