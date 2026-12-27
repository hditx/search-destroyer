# PaperPulse

Aplicación móvil en **Kotlin + Jetpack Compose** con backend en **Rust (Axum)** para descubrir, organizar, citar, anotar y leer papers científicos de acceso abierto (**Open Access**) de forma centralizada y **100 % offline**.

---

## Funcionalidades implementadas

### Descubrimiento y Búsqueda Multidisciplinaria
- **Agregador concurrente de fuentes gratuitas:** consulta **OpenAlex** (primaria) con respaldo en paralelo de **DOAJ**, **Europe PMC** y **arXiv** (sin API keys), además de adaptadores opcionales para **CORE v3** y **Semantic Scholar**.
- **Buscador simple + modo avanzado:** búsqueda rápida por palabra o título por defecto, con panel colapsable de **Búsqueda avanzada** (disciplina, formato PDF/HTML, autor, año mínimo) y paginación por cursor con caché TTL.
- **Etiquetas de afinidad multi-campo:** cada resultado se clasifica automáticamente con campo principal y secundario opcional (p. ej. `Marketing` + `Psicología`, `Arquitecturas Paralelas`, `Sociología`, `Inteligencia Artificial`, etc.).

### Recomendaciones Personalizadas (*Para ti*)
- Perfil dinámico de afinidad por tópicos con decaimiento temporal según los papers vistos, guardados y leídos.
- **Explicabilidad y control manual:** motivo de recomendación visible (`reasonSummary`), diálogo **Editar intereses** para definir tus áreas manualmente y feedback negativo (**«Mostrar menos de este tema»**) que oculta el paper y reduce el peso del tópico.

### Biblioteca Offline, Carpetas y Citas
- **Offline-first con WorkManager:** guarda papers en `Por leer`, `Leyendo` o `Leídos` y descarga automáticamente en segundo plano el **PDF** (con soporte `HTTP Range` reanudable) o el **artículo HTML limpio** (con fallback parcial si el sitio origen bloquea la extracción).
- **Colecciones / Carpetas personalizadas:** crea carpetas con color propio, asigna papers a múltiples carpetas desde `AddToCollectionSheet`, filtra tu biblioteca por carpeta y sincroniza cambios offline mediante `PendingSyncWorker`.
- **Gestión de citas y exportación:** copia o comparte citas en **BibTeX**, **APA 7**, **IEEE** y **RIS** desde cualquier tarjeta, desde el lector o exportando una **carpeta completa** (`.bib` / `.ris` compatible con Zotero y Mendeley).

### Lector Avanzado Dual (PDF Nativo + Modo Lectura)
- **Visor PDF táctil inmersivo (`PdfRenderer`):** pinch-to-zoom (`1x–4x`), doble toque para zoom, cambio de página por deslizamiento, barra superior auto-ocultable en 2 filas (configurable en Ajustes) e indicador independiente de página (`Pág. X / Y`).
- **Traducción al español:** extrae texto del PDF (`pdftotext`) o HTML, traduce al español y guarda el resultado offline en Room y SQLite.
- **Notas, Subrayados y Marcadores por página:** guarda apuntes, subrayados con color y marcadores rápidos por página/sección desde el lector, con salto directo a la página en modo PDF y sincronización offline.
- **Búsqueda dentro del documento e Índice (Tabla de Contenidos):** buscador de texto por página en PDF y con resaltado inline en Modo Lectura, más hojas de **Índice** para saltar directo a secciones (`Introducción`, `Metodología`, `Resultados`, `Conclusiones`) o a tus marcadores.
- **Resúmenes estructurados y Glosario asistido:** genera y cachea offline un resumen rápido (**Objetivo · Metodología · Hallazgos · Limitaciones**) y glosario de términos técnicos (funciona 100 % local sin costo por defecto, o mejorado con LLM configurando `GEMINI_API_KEY`).

### Personalización y Seguridad
- **Temas morados:** **Amatista Académico** y **Ciruela Intenso**, ambos en modo Claro, Oscuro o Sistema.
- **Autenticación Multi-Usuario y Modo Desarrollador aislado:** JWT (HS256) + refresh tokens rotativos + PBKDF2-HMAC-SHA256 con aislamiento estricto por `user_id` (esquemas SQLite y PostgreSQL). En builds debug (`AUTH_MODE=dev` + flavor `devDebug`) permite entrar sin login; en `--release` / flavor `prod` el bypass no se compila.
- **Endurecimiento de seguridad:** guardia SSRF con resolución DNS asíncrona y validación por redirección, rate limiting por IP, cabeceras de seguridad HTTP, validación allowlist de IDs/rangos/colores y WebView restringido.

---

## Estructura del monorepo

```text
.
├── backend/                  # API REST en Rust (Clean / Hexagonal Architecture)
│   ├── src/
│   │   ├── domain/           # Modelos, errores, auth JWT/Dev y puertos (traits)
│   │   ├── use_cases/        # PaperService, AuthService, CollectionService, NoteService, citas y clasificador
│   │   ├── adapters/         # OpenAlex, DOAJ, Europe PMC, arXiv, CORE, S2, SQLite, HTML/PDF, traductor, resumidor, caché
│   │   └── api/              # Rutas Axum, rate limiting y cabeceras de seguridad
│   ├── migrations/           # Migraciones SQLite secuenciales (0001–0008)
│   ├── migrations_postgres/  # Migraciones PostgreSQL listas para producción (0001–0005)
│   └── tests/                # Tests unitarios, seguridad, parsers, colecciones, notas y resúmenes
├── android/                  # App Android en Kotlin + Jetpack Compose (Material 3)
│   └── app/src/
│       ├── main/             # Dominio, Room (v7), Ktor, WorkManager y pantallas Compose
│       ├── dev/              # Config de red local/LAN exclusiva del flavor dev
│       └── test/             # Tests unitarios de contratos, citas, búsqueda y seguridad
├── contracts/openapi.yaml    # Contrato OpenAPI 3.1 sincronizado entre backend y app
├── scripts/                  # Scripts de desarrollo, build móvil, auditoría y E2E
├── .github/workflows/ci.yml  # Pipeline CI (fmt, clippy, tests Rust/Android y E2E)
├── .env.example              # Plantilla de variables de entorno (sin secretos)
└── Makefile                  # Comandos rápidos de build, ejecución y testing
```

---

## Requisitos previos

Para compilar y probar **PaperPulse** en local necesitas:

| Herramienta | Versión recomendada | Para qué se usa |
| :--- | :--- | :--- |
| **Rust (`rustup` + `cargo`)** | Estable (edición 2021) | Compilar y ejecutar el backend (`axum` + `sqlx`) |
| **`poppler-utils` (`pdftotext`)** | Cualquiera reciente | Extracción de texto de PDFs para traducción, búsqueda por página y resúmenes |
| **OpenJDK (JDK)** | 17 o 21 | Compilar la app Android con Gradle |
| **Android SDK** | `compileSdk 35`, `build-tools 34.0.0`, `platform-tools` (`adb`) | Compilar APKs (`minSdk 26` / Android 8.0+) y conectar emulador o móvil |
| **Emulador Android (AVD) o móvil físico** | Android 8.0+ (API 26+) | Ejecutar y probar la app |
| **`make` y `curl`** | Estándar del sistema | Atajos del `Makefile` y tests E2E |

### Instalación rápida de dependencias del sistema (Linux / macOS)

```bash
# Ubuntu / Debian
sudo apt update && sudo apt install -y poppler-utils openjdk-21-jdk make curl build-essential pkg-config

# Fedora
sudo dnf install -y poppler-utils java-21-openjdk-devel make curl gcc

# Arch Linux
sudo pacman -S poppler jdk21-openjdk make curl base-devel

# macOS (Homebrew)
brew install poppler openjdk@21

# Rust (si aún no lo tienes)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Verifica que todo esté en tu `PATH`:

```bash
rustc --version && cargo --version
pdftotext -v
java -version
adb version
```

---

## Paso a paso: instalación y ejecución en local

### Paso 1 — Clonar el repositorio y configurar entorno

```bash
git clone https://github.com/hditx/search-destroyer.git
cd search-destroyer
```

1. **Variables de entorno (opcional):** el backend funciona sin ninguna API key usando `OpenAlex`, `DOAJ`, `Europe PMC` y `arXiv`. Si deseas personalizar puertos o añadir claves opcionales:
   ```bash
   cp .env.example .env
   ```
2. **Ruta del Android SDK:** crea `android/local.properties` (ignorado por Git) apuntando a tu SDK:
   ```properties
   sdk.dir=/ruta/a/tu/Android/Sdk
   ```
   *(Ejemplo en Linux: `sdk.dir=/home/tu_usuario/Android/Sdk`; en macOS: `sdk.dir=/Users/tu_usuario/Library/Android/sdk`.)*

---

### Paso 2 — Levantar el backend Rust

- **Para probar con Emulador Android** (escucha en `127.0.0.1:8080`, modo dev sin login):
  ```bash
  make dev-backend
  ```
- **Para probar desde un Teléfono Físico en tu misma Wi-Fi** (escucha en `0.0.0.0:8080`):
  ```bash
  make dev-backend-lan
  ```

Verifica en otra terminal que el servidor respondió correctamente:

```bash
curl http://127.0.0.1:8080/health
# Esperado: {"status":"ok","service":"paperpulse-backend","authMode":"dev"}
```

---

### Paso 3A — Probar la app en Emulador Android

1. Abre tu emulador desde Android Studio o consola:
   ```bash
   emulator -avd <NOMBRE_DE_TU_AVD>
   ```
2. Compila, instala y abre **PaperPulse Dev** (`com.paperpulse.dev`, sin login obligatorio):
   ```bash
   make install-dev
   ```
   La app viene preconfigurada con `http://10.0.2.2:8080`, que conecta directo al `127.0.0.1:8080` de tu PC desde el emulador.

---

### Paso 3B — Compilar APK y probar en un Teléfono Físico

> **Nota de arquitectura:** el APK es el cliente móvil (con caché y lectura 100 % offline de lo guardado), mientras que el backend Rust corre en tu PC (para pruebas locales) o en un servidor con HTTPS (en producción).

1. Genera los APKs listos para transferir en la carpeta `dist/`:
   ```bash
   make mobile-apk
   ```
   Esto crea `dist/PaperPulse-Dev.apk` (sin login, permite HTTP en LAN) y `dist/PaperPulse-Prod-Debug.apk` (login JWT obligatorio, HTTPS estricto).

2. Instala `dist/PaperPulse-Dev.apk` en tu móvil copiando el archivo o por cable USB:
   ```bash
   adb install -r dist/PaperPulse-Dev.apk
   ```

3. Conecta el teléfono con tu backend Rust:
   - **Opción Wi-Fi (misma red):** corre `make dev-backend-lan` en tu PC, abre la app → **Ajustes** (icono superior) → **URL del Backend** y coloca `http://<IP-LAN-DE-TU-PC>:8080` (el script `make mobile-apk` imprime automáticamente la IP LAN detectada).
   - **Opción cable USB (sin abrir puertos en Wi-Fi):** con `make dev-backend` corriendo, ejecuta:
     ```bash
     adb reverse tcp:8080 tcp:8080
     ```
     y en **Ajustes → URL del Backend** guarda `http://127.0.0.1:8080`.

---

### Paso 3C — Probar el modo Producción con Login JWT real

```bash
# Terminal 1: backend con autenticación JWT estricta
AUTH_MODE=jwt JWT_SECRET="cambia-este-secreto-por-al-menos-32-caracteres" \
  BIND_HOST=127.0.0.1 PORT=8080 \
  cargo run --manifest-path backend/Cargo.toml

# Terminal 2: compilar e instalar PaperPulse (flavor prod, login obligatorio)
make prod-apk
adb install -r android/app/build/outputs/apk/prod/debug/app-prod-debug.apk
```

Ambos flavors (`com.paperpulse.dev` y `com.paperpulse`) tienen distinto `applicationId`, por lo que pueden convivir instalados a la vez en el mismo dispositivo.

---

## Cómo ejecutar las pruebas

Todos los comandos están centralizados en el [Makefile](Makefile) (ejecuta `make help` para listarlos):

| Comando | Qué verifica |
| :--- | :--- |
| `make lint` | `cargo fmt --check` y `cargo clippy --all-targets` (0 warnings) |
| `make test-rust` | 29 tests Rust: seguridad/SSRF/rate-limit/JWT, parsers de fuentes, recomendaciones v2, colecciones, exportación de citas, notas y resúmenes |
| `make test-android` | Tests unitarios Android en flavors `dev` y `prod`: contratos JSON, seguridad, `CitationFormatter` y `ReaderSearchEngine` |
| `make test` | Ejecuta `test-rust` + `test-android` |
| `make security` | Auditoría estática de secretos + suites de seguridad Rust y Android (`dev` y `prod`) |
| `make e2e` | Levanta el backend Rust real contra una BD temporal y ejecuta **12 pruebas End-to-End** (cabeceras, XSS/inyección, JWT, caché TTL, rate-limit, recomendaciones v2, colecciones, citas, notas y resúmenes) |
| `make check-all` | Validación completa: `lint` + `test` + `security` + `e2e` |

---

## Variables de entorno del backend

Todas son opcionales en desarrollo (ver [.env.example](.env.example)):

| Variable | Por defecto | Descripción |
| :--- | :--- | :--- |
| `AUTH_MODE` | `dev` *(debug)* / `jwt` *(release)* | En compilaciones `--release` siempre se fuerza `jwt` |
| `JWT_SECRET` | Aleatorio efímero en debug | **Obligatorio en `--release`** (mínimo 32 caracteres) |
| `BIND_HOST` | `127.0.0.1` | Usa `0.0.0.0` solo en LAN o contenedor |
| `PORT` | `8080` | Puerto HTTP del backend |
| `DATABASE_URL` | `sqlite://paperpulse.db?mode=rwc` | Cadena SQLite (migraciones PostgreSQL en `backend/migrations_postgres/`) |
| `RATE_LIMIT_PER_MINUTE` | `120` | Límite de peticiones por IP/minuto (`/health` exento) |
| `TRUST_PROXY` | `false` | Activar solo detrás de un reverse proxy confiable (`X-Forwarded-For`) |
| `CORS_ALLOWED_ORIGINS` | `http://localhost,http://127.0.0.1` | Orígenes CORS permitidos separados por coma |
| `OPENALEX_EMAIL` / `OPENALEX_API_KEY` | — | Opcional; mejora cuota y velocidad en OpenAlex |
| `CORE_API_KEY` | — | Opcional; activa el adaptador **CORE v3** full-text |
| `SEMANTIC_SCHOLAR_API_KEY` | — | Opcional; activa el adaptador **Semantic Scholar** |
| `GEMINI_API_KEY` | — | Opcional; usa Gemini para resúmenes estructurados (sin clave usa el resumidor extractivo local gratuito) |

---

## Contrato REST API

La especificación completa de endpoints y esquemas está documentada en [contracts/openapi.yaml](contracts/openapi.yaml):

- **Salud y Auth:** `GET /health`, `POST /v1/auth/{register,login,refresh,logout}`, `GET /v1/auth/me`
- **Papers y Lector:** `GET /v1/papers/recent`, `GET /v1/papers/search`, `GET /v1/papers/{id}/content`, `GET /v1/papers/{id}/pdf` (`Range`), `GET /v1/papers/{id}/pages`, `POST /v1/papers/{id}/translate`, `POST /v1/papers/{id}/summarize`
- **Recomendaciones e Intereses:** `GET /v1/recommendations`, `POST /v1/events/view`, `POST /v1/events/dismiss`, `PUT/DELETE /v1/profile/topics`
- **Biblioteca, Carpetas, Citas y Notas:** `GET /v1/library`, `PUT/DELETE /v1/library/{id}`, `GET/POST /v1/collections`, `PUT/DELETE /v1/collections/{id}`, `PUT/DELETE /v1/collections/{id}/papers/{paperId}`, `GET /v1/collections/{id}/export`, `GET/POST /v1/papers/{id}/notes`, `DELETE /v1/papers/{id}/notes/{noteId}`
