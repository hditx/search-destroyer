#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
DIST_DIR="${ROOT_DIR}/dist"
mkdir -p "$DIST_DIR"

echo "🔨 Compilando PaperPulse Dev y Prod APKs..."
"${ROOT_DIR}/android/gradlew" -p "${ROOT_DIR}/android" assembleDevDebug assembleProdDebug --offline

DEV_SRC="${ROOT_DIR}/android/app/build/outputs/apk/dev/debug/app-dev-debug.apk"
PROD_SRC="${ROOT_DIR}/android/app/build/outputs/apk/prod/debug/app-prod-debug.apk"

DEV_OUT="${DIST_DIR}/PaperPulse-Dev.apk"
PROD_OUT="${DIST_DIR}/PaperPulse-Prod-Debug.apk"

cp "$DEV_SRC" "$DEV_OUT"
cp "$PROD_SRC" "$PROD_OUT"

LAN_IP="$(hostname -I 2>/dev/null | awk '{print $1}')"

echo ""
echo "✅ APKs listos para copiar a tu móvil:"
ls -lh "$DEV_OUT" "$PROD_OUT"
sha256sum "$DEV_OUT" "$PROD_OUT"
echo ""
echo "📲 Cómo probar en tu teléfono:"
echo "  1. Copia dist/PaperPulse-Dev.apk al teléfono (o conecta por USB y corre: adb install -r dist/PaperPulse-Dev.apk)"
echo "  2. En tu PC ejecuta el backend en LAN: make dev-backend-lan"
if [[ -n "$LAN_IP" ]]; then
  echo "  3. En la app ve a Ajustes (icono superior) -> URL del Backend y coloca: http://${LAN_IP}:8080"
else
  echo "  3. En la app ve a Ajustes -> URL del Backend y coloca: http://<IP-LAN-DE-TU-PC>:8080"
fi
echo "  Alternativa por cable USB: adb reverse tcp:8080 tcp:8080 y usa http://127.0.0.1:8080"
