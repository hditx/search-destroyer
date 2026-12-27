.PHONY: help dev-backend dev-backend-lan dev-apk prod-apk mobile-apk install-dev \
        test test-rust test-android lint e2e security check-all clean

BACKEND_DIR := backend
ANDROID_DIR := android
CARGO_MANIFEST := $(BACKEND_DIR)/Cargo.toml
GRADLEW := $(ANDROID_DIR)/gradlew -p $(ANDROID_DIR)

help: ## Muestra todos los comandos disponibles
	@grep -E '^[a-zA-Z0-9_-]+:.*?## ' $(MAKEFILE_LIST) | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[35m%-18s\033[0m %s\n", $$1, $$2}'

dev-backend: ## Inicia el backend Rust en modo desarrollador (sin login, 127.0.0.1:8080)
	@bash scripts/dev_backend.sh

dev-backend-lan: ## Inicia el backend Rust expuesto en LAN (0.0.0.0:8080) para teléfono físico
	@LAN=1 bash scripts/dev_backend.sh

dev-apk: ## Compila el APK de desarrollo (PaperPulse Dev, sin login obligatorio)
	@$(GRADLEW) assembleDevDebug

prod-apk: ## Compila el APK de producción debug/verificación (PaperPulse, login obligatorio)
	@$(GRADLEW) assembleProdDebug

mobile-apk: ## Compila y exporta PaperPulse-Dev.apk y PaperPulse-Prod-Debug.apk en dist/ listos para móvil
	@bash scripts/build_mobile_apk.sh

install-dev: ## Compila, instala y abre PaperPulse Dev en el emulador/dispositivo ADB
	@bash scripts/install_dev.sh

test-rust: ## Ejecuta tests unitarios, seguridad e integración del backend Rust
	@cargo test --manifest-path $(CARGO_MANIFEST)

test-android: ## Ejecuta tests unitarios, contratos y seguridad de Android (dev + prod)
	@$(GRADLEW) testDevDebugUnitTest testProdDebugUnitTest

test: test-rust test-android ## Ejecuta todos los tests (Rust + Android)

lint: ## Verifica formato y clippy en Rust
	@cargo fmt --manifest-path $(CARGO_MANIFEST) -- --check
	@cargo clippy --manifest-path $(CARGO_MANIFEST) --all-targets

e2e: ## Ejecuta el smoke test End-to-End levantando el backend Rust real
	@bash scripts/e2e_smoke_test.sh

security: ## Ejecuta la auditoría de seguridad completa (estática + tests Rust + tests Android)
	@bash scripts/security_audit.sh

check-all: lint test security e2e ## Validación completa (lint + tests + seguridad + E2E)

clean: ## Limpia artefactos de compilación (Rust y Gradle)
	@cargo clean --manifest-path $(CARGO_MANIFEST)
	@$(GRADLEW) clean
