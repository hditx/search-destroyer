#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

echo "=== [1/3] Escaneo estático de secretos y patrones inseguros ==="
if grep -rnE "(AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|-----BEGIN (RSA|EC|PRIVATE) KEY-----)" \
  "${ROOT_DIR}/backend/src" "${ROOT_DIR}/android/app/src" 2>/dev/null; then
  echo "❌ Posible secreto hardcodeado detectado."
  exit 1
fi
echo "✅ Sin secretos hardcodeados."

echo "=== [2/3] Tests de seguridad del backend Rust ==="
cargo test --offline --manifest-path "${ROOT_DIR}/backend/Cargo.toml" --test security_and_integration_tests

echo "=== [3/3] Tests de seguridad de la app Android (dev y prod) ==="
"${ROOT_DIR}/android/gradlew" -p "${ROOT_DIR}/android" \
  testDevDebugUnitTest --tests "com.paperpulse.SecurityAndE2eContractTest" \
  testProdDebugUnitTest --tests "com.paperpulse.SecurityAndE2eContractTest"

echo "✅ Auditoría de seguridad completa aprobada."
