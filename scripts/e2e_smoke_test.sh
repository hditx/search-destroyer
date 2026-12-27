#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
PORT="${E2E_PORT:-18089}"
DB_FILE="$(mktemp /tmp/paperpulse_e2e_XXXXXX.db)"
BIN="$ROOT_DIR/backend/target/debug/paperpulse-backend"

cleanup() {
  if [[ -n "${SERVER_PID:-}" ]]; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -f "$DB_FILE" "${DB_FILE}-shm" "${DB_FILE}-wal"
}
trap cleanup EXIT

if [[ ! -x "$BIN" ]]; then
  echo "Building backend binary..."
  cargo build --manifest-path "$ROOT_DIR/backend/Cargo.toml"
fi

BIND_HOST="127.0.0.1" PORT="$PORT" DATABASE_URL="sqlite://${DB_FILE}?mode=rwc" "$BIN" > /tmp/paperpulse_e2e.log 2>&1 &
SERVER_PID=$!

for _ in $(seq 1 25); do
  if curl -sf "http://127.0.0.1:${PORT}/health" >/dev/null 2>&1; then
    break
  fi
  sleep 0.2
done

echo "[1/12] Health, Auth Dev Mode & Security Headers..."
HEADERS="$(curl -sSI "http://127.0.0.1:${PORT}/health")"
grep -qi "x-content-type-options: nosniff" <<< "$HEADERS"
grep -qi "x-frame-options: DENY" <<< "$HEADERS"
grep -qi "referrer-policy: no-referrer" <<< "$HEADERS"

ME_JSON="$(curl -sf "http://127.0.0.1:${PORT}/v1/auth/me")"
grep -q '"userId":"dev-local-user"' <<< "$ME_JSON"
grep -q '"isDevBypass":true' <<< "$ME_JSON"

ME_CUSTOM="$(curl -sf -H "X-Dev-User: qa_tester" "http://127.0.0.1:${PORT}/v1/auth/me")"
grep -q '"userId":"qa_tester"' <<< "$ME_CUSTOM"

echo "[2/12] Rejecting oversized / symbol-only search & invalid yearFrom..."
CODE_EMPTY="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${PORT}/v1/papers/search?q=%28%29%5B%5D%3A%2A")"
[[ "$CODE_EMPTY" == "400" ]]
CODE_YEAR="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${PORT}/v1/papers/search?q=marketing&yearFrom=99999")"
[[ "$CODE_YEAR" == "400" ]]

echo "[3/12] Rejecting cache-key injection & invalid translation language..."
CODE_ID="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${PORT}/v1/papers/W1001:es/content")"
[[ "$CODE_ID" == "400" ]]
CODE_PAGES_ID="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${PORT}/v1/papers/W1001:es/pages")"
[[ "$CODE_PAGES_ID" == "400" ]]
CODE_LANG="$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://127.0.0.1:${PORT}/v1/papers/W1001/translate?target=evil")"
[[ "$CODE_LANG" == "400" ]]

echo "[4/12] Rejecting multi-range DoS header..."
CODE_RANGE="$(curl -s -o /dev/null -w '%{http_code}' -H "Range: bytes=0-1, 2-3" "http://127.0.0.1:${PORT}/v1/papers/W1001/pdf")"
[[ "$CODE_RANGE" == "400" ]]

echo "[5/12] Rejecting untrusted browser CORS origin..."
CORS_RES="$(curl -sSI -H "Origin: https://evil.example" "http://127.0.0.1:${PORT}/health")"
if grep -qi "access-control-allow-origin" <<< "$CORS_RES"; then
  echo "ERROR: Untrusted origin received ACAO header!"
  exit 1
fi

echo "[6/12] Verifying strict AUTH_MODE=jwt rejects anonymous & accepts real JWT login..."
JWT_PORT="$((PORT + 1))"
JWT_DB="$(mktemp /tmp/paperpulse_jwt_XXXXXX.db)"
AUTH_MODE="jwt" JWT_SECRET="e2e-test-jwt-secret-key-at-least-32-chars" BIND_HOST="127.0.0.1" PORT="$JWT_PORT" DATABASE_URL="sqlite://${JWT_DB}?mode=rwc" "$BIN" > /dev/null 2>&1 &
JWT_PID=$!
for _ in $(seq 1 20); do
  if curl -sf "http://127.0.0.1:${JWT_PORT}/health" >/dev/null 2>&1; then break; fi
  sleep 0.2
done
CODE_JWT="$(curl -s -o /dev/null -w '%{http_code}' -H "X-Dev-User: attacker" "http://127.0.0.1:${JWT_PORT}/v1/auth/me")"
[[ "$CODE_JWT" == "401" ]]

REG_JSON="$(curl -sf -X POST -H "Content-Type: application/json" \
  -d '{"email":"e2e@example.org","password":"TestPassword123","displayName":"E2E User"}' \
  "http://127.0.0.1:${JWT_PORT}/v1/auth/register")"
ACCESS_TOKEN="$(printf '%s' "$REG_JSON" | sed -n 's/.*"accessToken":"\([^"]*\)".*/\1/p')"
[[ -n "$ACCESS_TOKEN" ]]

AUTH_ME="$(curl -sf -H "Authorization: Bearer ${ACCESS_TOKEN}" "http://127.0.0.1:${JWT_PORT}/v1/auth/me")"
grep -q '"email":"e2e@example.org"' <<< "$AUTH_ME"
grep -q '"isDevBypass":false' <<< "$AUTH_ME"

kill "$JWT_PID" 2>/dev/null || true
wait "$JWT_PID" 2>/dev/null || true
rm -f "$JWT_DB" "${JWT_DB}-shm" "${JWT_DB}-wal"

echo "[7/12] Verifying invalid pagination cursor rejected..."
CODE_CURSOR="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${PORT}/v1/papers/recent?cursor=999")"
[[ "$CODE_CURSOR" == "400" ]]

echo "[8/12] Live search + fieldTag + TTL cache hit + rate-limit headers..."
SEARCH_HEADERS="$(mktemp /tmp/paperpulse_hdr_XXXXXX)"
SEARCH_JSON="$(curl -sf -D "$SEARCH_HEADERS" "http://127.0.0.1:${PORT}/v1/papers/search?q=parallel&limit=2")"
grep -q '"fieldTag"' <<< "$SEARCH_JSON"
grep -qi "x-ratelimit-limit:" "$SEARCH_HEADERS"
SEARCH_CACHED="$(curl -sf "http://127.0.0.1:${PORT}/v1/papers/search?q=parallel&limit=2")"
grep -q '"cached":true' <<< "$SEARCH_CACHED"
rm -f "$SEARCH_HEADERS"

echo "[9/12] Recommendations v2: manual interests + negative feedback dismiss + validation..."
INT_JSON="$(curl -sf -X PUT -H "Content-Type: application/json" \
  -d '{"topics":["Marketing","Psicología"]}' \
  "http://127.0.0.1:${PORT}/v1/profile/topics")"
grep -q '"Marketing"' <<< "$INT_JSON"
grep -q '"Psicología"' <<< "$INT_JSON"

DISMISS_JSON="$(curl -sf -X POST -H "Content-Type: application/json" \
  -d '{"paperId":"W1001","topic":"Marketing","reason":"less_topic"}' \
  "http://127.0.0.1:${PORT}/v1/events/dismiss")"
grep -q '"Psicología"' <<< "$DISMISS_JSON"

CODE_BAD_DISMISS="$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Content-Type: application/json" \
  -d '{"paperId":"W1:es"}' \
  "http://127.0.0.1:${PORT}/v1/events/dismiss")"
[[ "$CODE_BAD_DISMISS" == "400" ]]

CODE_EMPTY_INT="$(curl -s -o /dev/null -w '%{http_code}' -X PUT -H "Content-Type: application/json" \
  -d '{"topics":[]}' \
  "http://127.0.0.1:${PORT}/v1/profile/topics")"
[[ "$CODE_EMPTY_INT" == "400" ]]

echo "[10/12] Collections CRUD, paper membership, citation export, user isolation & validation..."
COL_JSON="$(curl -sf -X POST -H "Content-Type: application/json" -H "X-Dev-User: alice" \
  -d '{"id":"col_e2e_1","name":"Tesis E2E","colorHex":"#8b5cf6"}' \
  "http://127.0.0.1:${PORT}/v1/collections")"
grep -q '"id":"col_e2e_1"' <<< "$COL_JSON"
grep -q '"colorHex":"#8B5CF6"' <<< "$COL_JSON"

ADD_JSON="$(curl -sf -X PUT -H "X-Dev-User: alice" \
  "http://127.0.0.1:${PORT}/v1/collections/col_e2e_1/papers/W1001")"
grep -q '"paperCount":1' <<< "$ADD_JSON"

EXP_HEADERS="$(mktemp /tmp/paperpulse_exp_XXXXXX)"
curl -sf -D "$EXP_HEADERS" -H "X-Dev-User: alice" \
  "http://127.0.0.1:${PORT}/v1/collections/col_e2e_1/export?format=bibtex" > /dev/null
grep -qi "tesis_e2e.bib" "$EXP_HEADERS"
rm -f "$EXP_HEADERS"

CODE_BAD_FMT="$(curl -s -o /dev/null -w '%{http_code}' -H "X-Dev-User: alice" \
  "http://127.0.0.1:${PORT}/v1/collections/col_e2e_1/export?format=invalid")"
[[ "$CODE_BAD_FMT" == "400" ]]

CODE_BOB_EXP="$(curl -s -o /dev/null -w '%{http_code}' -H "X-Dev-User: bob" \
  "http://127.0.0.1:${PORT}/v1/collections/col_e2e_1/export?format=ris")"
[[ "$CODE_BOB_EXP" == "404" ]]

CODE_BOB_DEL="$(curl -s -o /dev/null -w '%{http_code}' -X DELETE -H "X-Dev-User: bob" \
  "http://127.0.0.1:${PORT}/v1/collections/col_e2e_1")"
[[ "$CODE_BOB_DEL" == "404" ]]

CODE_BAD_COLOR="$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Content-Type: application/json" \
  -d '{"name":"Bad","colorHex":"not-a-color"}' \
  "http://127.0.0.1:${PORT}/v1/collections")"
[[ "$CODE_BAD_COLOR" == "400" ]]

CODE_ALICE_DEL="$(curl -s -o /dev/null -w '%{http_code}' -X DELETE -H "X-Dev-User: alice" \
  "http://127.0.0.1:${PORT}/v1/collections/col_e2e_1")"
[[ "$CODE_ALICE_DEL" == "204" ]]

echo "[11/12] Notes, highlights & bookmarks CRUD, user isolation & validation..."
NOTE_JSON="$(curl -sf -X POST -H "Content-Type: application/json" -H "X-Dev-User: alice" \
  -d '{"id":"note_e2e_1","kind":"highlight","pageNumber":3,"quoteText":"Key finding","colorHex":"#a855f7"}' \
  "http://127.0.0.1:${PORT}/v1/papers/W1001/notes")"
grep -q '"id":"note_e2e_1"' <<< "$NOTE_JSON"
grep -q '"colorHex":"#A855F7"' <<< "$NOTE_JSON"

NOTES_ALICE="$(curl -sf -H "X-Dev-User: alice" "http://127.0.0.1:${PORT}/v1/papers/W1001/notes")"
grep -q '"note_e2e_1"' <<< "$NOTES_ALICE"

CODE_BOB_NOTE_DEL="$(curl -s -o /dev/null -w '%{http_code}' -X DELETE -H "X-Dev-User: bob" \
  "http://127.0.0.1:${PORT}/v1/papers/W1001/notes/note_e2e_1")"
[[ "$CODE_BOB_NOTE_DEL" == "404" ]]

CODE_BAD_PAGE="$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "Content-Type: application/json" \
  -d '{"kind":"bookmark","pageNumber":0}' \
  "http://127.0.0.1:${PORT}/v1/papers/W1001/notes")"
[[ "$CODE_BAD_PAGE" == "400" ]]

CODE_ALICE_NOTE_DEL="$(curl -s -o /dev/null -w '%{http_code}' -X DELETE -H "X-Dev-User: alice" \
  "http://127.0.0.1:${PORT}/v1/papers/W1001/notes/note_e2e_1")"
[[ "$CODE_ALICE_NOTE_DEL" == "204" ]]

echo "[12/12] Structured summary + glossary endpoint & input validation..."
FIRST_PAPER_ID="$(printf '%s' "$SEARCH_JSON" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')"
if [[ -n "$FIRST_PAPER_ID" ]]; then
  SUM_JSON="$(curl -sf -X POST "http://127.0.0.1:${PORT}/v1/papers/${FIRST_PAPER_ID}/summarize?lang=es")"
  grep -q '"objective"' <<< "$SUM_JSON"
  grep -q '"methodology"' <<< "$SUM_JSON"
  grep -q '"findings"' <<< "$SUM_JSON"
  grep -q '"glossary"' <<< "$SUM_JSON"
fi
CODE_BAD_SUM_LANG="$(curl -s -o /dev/null -w '%{http_code}' -X POST \
  "http://127.0.0.1:${PORT}/v1/papers/W1001/summarize?lang=evil")"
[[ "$CODE_BAD_SUM_LANG" == "400" ]]

echo "✅ All 12 E2E security, cache, pagination, recommendations v2, collections, citations, notes & summaries checks passed!"
