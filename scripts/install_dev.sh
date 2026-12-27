#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ADB="${ANDROID_HOME:-$HOME/Android/Sdk}/platform-tools/adb"
APK="${ROOT_DIR}/android/app/build/outputs/apk/dev/debug/app-dev-debug.apk"

echo "🔨 Compilando PaperPulse Dev (flavor devDebug)..."
"${ROOT_DIR}/android/gradlew" -p "${ROOT_DIR}/android" assembleDevDebug

echo "📱 Instalando ${APK}..."
"$ADB" install -r "$APK"

echo "🚀 Abriendo PaperPulse Dev (com.paperpulse.dev)..."
"$ADB" shell am force-stop com.paperpulse.dev
"$ADB" shell am start -n com.paperpulse.dev/com.paperpulse.MainActivity
