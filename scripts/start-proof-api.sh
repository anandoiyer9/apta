#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: $0 conventional|weilliptic PORT" >&2
  exit 2
fi

mode=$1
port=$2
if [[ ! $port =~ ^[0-9]+$ ]] || (( port < 1024 || port > 65535 )); then
  echo "invalid proof port: $port" >&2
  exit 2
fi

script_directory=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repository_root=$(CDPATH= cd -- "$script_directory/.." && pwd)
state_directory=${APTA_PROOF_STATE_DIR:-/tmp/apta-proof-apis}
mkdir -p "$state_directory"

pid_file="$state_directory/$mode-$port.pid"
log_file="$state_directory/$mode-$port.log"

if [[ -f $pid_file ]]; then
  existing_pid=$(<"$pid_file")
  if [[ $existing_pid =~ ^[0-9]+$ ]] && kill -0 "$existing_pid" 2>/dev/null; then
    echo "$mode proof API is already running as PID $existing_pid"
    exit 0
  fi
  rm -f "$pid_file"
fi

if lsof -nP -iTCP:"$port" -sTCP:LISTEN >/dev/null 2>&1; then
  echo "port $port is already in use" >&2
  exit 1
fi

case "$mode" in
  conventional)
    application_repository=${APTA_CONVENTIONAL_REPO:-/Users/anandr/Documents/GitHub/apta}
    database_url=${APTA_CONVENTIONAL_DATABASE_URL:-postgresql:///apta_conventional_demo_20260828}
    environment=(
      "DATABASE_URL=$database_url"
      "APP_BIND=127.0.0.1:$port"
      "APP_CORS_ORIGINS=http://127.0.0.1:4410,http://localhost:4410"
    )
    ;;
  weilliptic)
    application_repository=${APTA_WEILLIPTIC_REPO:-$repository_root}
    database_url=${APTA_WEILLIPTIC_DATABASE_URL:-postgresql:///apta}
    required_variables=(
      WEILLIPTIC_ACCOUNT_FILE
      WEILLIPTIC_STEP_AGENT_CONTRACT_ID
      WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID
      APTA_ENVELOPE_MASTER_KEY_FILE
    )
    for variable_name in "${required_variables[@]}"; do
      if [[ -z ${!variable_name:-} ]]; then
        echo "required environment variable is not set: $variable_name" >&2
        exit 2
      fi
    done
    environment=(
      "DATABASE_URL=$database_url"
      "APP_BIND=127.0.0.1:$port"
      "APP_CORS_ORIGINS=http://127.0.0.1:4411,http://localhost:4411"
      "WEILLIPTIC_ACCOUNT_FILE=$WEILLIPTIC_ACCOUNT_FILE"
      "WEILLIPTIC_WALLET_FORMAT=${WEILLIPTIC_WALLET_FORMAT:-account_export}"
      "WEILLIPTIC_CEREBRUM_NAMESPACE=${WEILLIPTIC_CEREBRUM_NAMESPACE:-apta-mortgage}"
      "WEILLIPTIC_STEP_AGENT_CONTRACT_ID=$WEILLIPTIC_STEP_AGENT_CONTRACT_ID"
      "WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID=$WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID"
      "APTA_HANDOFF_PROTECTION_MODE=${APTA_HANDOFF_PROTECTION_MODE:-secure_envelope}"
      "APTA_ENVELOPE_MASTER_KEY_FILE=$APTA_ENVELOPE_MASTER_KEY_FILE"
    )
    ;;
  *)
    echo "unsupported proof mode: $mode" >&2
    exit 2
    ;;
esac

branch=$(git -C "$application_repository" branch --show-current)
echo "Repository : $application_repository"
echo "Branch     : ${branch:-detached revision}"
echo "Database   : ${database_url#postgresql:///}"
echo "Command    : cargo run -p apta-api"

(
  cd "$application_repository"
  exec env "${environment[@]}" cargo run -p apta-api
) >"$log_file" 2>&1 &
api_pid=$!
echo "$api_pid" >"$pid_file"

ready=false
for _ in $(seq 1 720); do
  if curl -fsS "http://127.0.0.1:$port/api/health" >/dev/null 2>&1; then
    ready=true
    break
  fi
  if ! kill -0 "$api_pid" 2>/dev/null; then
    break
  fi
  sleep 0.25
done

if [[ $ready != true ]]; then
  echo "API did not become healthy" >&2
  tail -n 20 "$log_file" >&2 || true
  "$script_directory/stop-proof-api.sh" "$mode" "$port" >/dev/null 2>&1 || true
  exit 1
fi

echo "Rust API is live on 127.0.0.1:$port (PID $api_pid)"
curl -fsS "http://127.0.0.1:$port/api/health"
echo
echo "Recent startup log:"
tail -n 5 "$log_file" | sed $'s/\033\\[[0-9;]*m//g'
