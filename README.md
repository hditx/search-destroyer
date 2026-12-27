# PaperPulse

Aplicación móvil en **Kotlin + Jetpack Compose** con backend en **Rust (Axum)** para buscar, organizar y leer papers científicos de acceso abierto (OpenAlex + extracción limpia de contenido cuando no hay PDF), con recomendaciones basadas en tópicos y descarga automática en segundo plano para lectura **100 % offline**.

## Estructura del monorepo

- `backend/` — API REST en Rust (Clean Architecture: `domain`, `use_cases`, `adapters`, `api`) con SQLite, adaptador OpenAlex, extractor HTML/JATS y proxy PDF con soporte `Range`.
- `android/` — App Android en Kotlin + Jetpack Compose (Material 3, temas **Amatista Académico** y **Ciruela Intenso** en modo claro/oscuro, Room + WorkManager para descarga offline en segundo plano y lector dual PDF / Modo Lectura).
- `contracts/openapi.yaml` — Contrato REST sincronizado entre backend y cliente móvil.

## Arranque rápido con `make`

Ejecuta `make help` para ver todos los comandos disponibles:

```bash
make dev-backend      # Backend Rust en modo dev (sin login, 127.0.0.1:8080)
make dev-backend-lan  # Backend Rust en LAN (0.0.0.0:8080) para teléfono físico
make dev-apk          # Compila PaperPulse Dev (flavor devDebug, sin login)
make prod-apk         # Compila PaperPulse Prod (flavor prodDebug, login obligatorio)
make install-dev      # Compila, instala y abre PaperPulse Dev en el emulador/ADB
make test             # Tests Rust + Android (dev y prod)
make security         # Auditoría de seguridad completa
make e2e              # Smoke tests End-to-End contra el backend real
make check-all        # Lint + tests + seguridad + E2E
```

Variables de entorno opcionales para el backend:
- `AUTH_MODE=dev|jwt` *(en builds `--release` siempre se fuerza `jwt`)*
- `JWT_SECRET=...` *(obligatorio en `--release`, mín. 32 caracteres)*
- `BIND_HOST=127.0.0.1` *(usa `0.0.0.0` solo en LAN)*
- `PORT=8080`
- `RATE_LIMIT_PER_MINUTE=120` *(límite por IP/minuto)*
- `DATABASE_URL=sqlite://paperpulse.db?mode=rwc` *(esquema PostgreSQL listo en `backend/migrations_postgres/`)*
- `OPENALEX_EMAIL=...` / `OPENALEX_API_KEY=...` *(opcional; OpenAlex gratis con key personal)*
- `CORE_API_KEY=...` *(opcional; activa respaldo CORE v3 full-text)*
- `SEMANTIC_SCHOLAR_API_KEY=...` *(opcional; activa respaldo Semantic Scholar Graph API)*
- `GEMINI_API_KEY=...` *(opcional; mejora `POST /v1/papers/{id}/summarize` con LLM; sin key usa resumidor extractivo local gratuito)*
- `CORS_ALLOWED_ORIGINS=http://localhost:3000` *(opcional)*
