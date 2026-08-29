#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: $0 conventional|weilliptic PORT" >&2
  exit 2
fi

mode=$1
port=$2
state_directory=${APTA_PROOF_STATE_DIR:-/tmp/apta-proof-apis}
pid_file="$state_directory/$mode-$port.pid"

if [[ ! -f $pid_file ]]; then
  echo "No $mode proof API PID file was present"
  exit 0
fi

api_pid=$(<"$pid_file")
if [[ ! $api_pid =~ ^[0-9]+$ ]]; then
  echo "Invalid PID file: $pid_file" >&2
  exit 1
fi

if kill -0 "$api_pid" 2>/dev/null; then
  kill "$api_pid"
  for _ in $(seq 1 50); do
    if ! kill -0 "$api_pid" 2>/dev/null; then
      break
    fi
    sleep 0.1
  done
  if kill -0 "$api_pid" 2>/dev/null; then
    kill -9 "$api_pid"
  fi
fi

rm -f "$pid_file"
echo "Stopped $mode proof API on port $port"
