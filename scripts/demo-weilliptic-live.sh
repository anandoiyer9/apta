#!/usr/bin/env bash
set -euo pipefail

apta_repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

export WEILLIPTIC_ACCOUNT_FILE="${WEILLIPTIC_ACCOUNT_FILE:-/Users/anandr/Downloads/gaccount0.wc}"
export WEILLIPTIC_WALLET_FORMAT="${WEILLIPTIC_WALLET_FORMAT:-auto}"
export WEILLIPTIC_CEREBRUM_NAMESPACE="${WEILLIPTIC_CEREBRUM_NAMESPACE:-apta-mortgage}"
export WEILLIPTIC_STEP_AGENT_CONTRACT_ID="${WEILLIPTIC_STEP_AGENT_CONTRACT_ID:-aaaaaazbus5sfz7sj65s3kfyje7x6h3cgoi4z5me3c6iaubiroool54x3y}"
export WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID="${WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID:-aaaaaaz6gpj4fhca3yj5h3fjmekqh7yhfyjo4ndo4j2wtued73glpjd3c4}"
export WEILLIPTIC_TCRYPT_CONTRACT_ID="${WEILLIPTIC_TCRYPT_CONTRACT_ID:-aaaaaa4vfhlzns5j45jheptzcedljf7ms77svqt7an3xovbks2rn3b5sii}"
export DATABASE_URL="${DATABASE_URL:-postgres://anandr@127.0.0.1:5432/apta}"
export APP_BIND="${APP_BIND:-127.0.0.1:8311}"
export APP_CORS_ORIGINS="${APP_CORS_ORIGINS:-http://localhost:4311}"

if [[ ! -r "$WEILLIPTIC_ACCOUNT_FILE" ]]; then
  echo "The Weilliptic account export is not readable: $WEILLIPTIC_ACCOUNT_FILE" >&2
  exit 2
fi

cd "$apta_repo_dir"
exec cargo run -p apta-api
