#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
export AUTH_MODE="${AUTH_MODE:-dev}"
export PORT="${PORT:-8080}"
export DATABASE_URL="${DATABASE_URL:-sqlite://${ROOT_DIR}/paperpulse.db?mode=rwc}"

if [[ "${LAN:-0}" == "1" ]]; then
  export BIND_HOST="0.0.0.0"
else
  export BIND_HOST="${BIND_HOST:-127.0.0.1}"
fi

echo "🚀 PaperPulse Rust Backend | AUTH_MODE=${AUTH_MODE} | http://${BIND_HOST}:${PORT}"
exec cargo run --manifest-path "${ROOT_DIR}/backend/Cargo.toml"
