#!/usr/bin/env bash
# Launches MathNotes bound to a freshly started, network-isolated Ollama instance
# (`bwrap --unshare-net`, read-only weights, mutually authenticated loopback bridge)
# in a single command — no second terminal required.
#
# Usage:
#   bash tools/ocr/run-mathnotes-isolated.sh [--port PORT] [--dev | --binary PATH]
#
# When MathNotes exits (or on Ctrl+C / SIGTERM), the isolated Ollama bridge and
# sandbox namespace are terminated and the private session token is wiped.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
ISOLATED_RUNNER="$SCRIPT_DIR/run-ollama-isolated.sh"

PORT=""
MODE="auto"
BINARY_PATH=""

while [ "$#" -gt 0 ]; do
  case "$1" in
    --port)
      PORT="$2"
      shift 2
      ;;
    --dev)
      MODE="dev"
      shift
      ;;
    --binary)
      MODE="binary"
      BINARY_PATH="$2"
      shift 2
      ;;
    -h|--help)
      sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "Nieznana opcja: $1" >&2
      exit 2
      ;;
  esac
done

if [ ! -f "$ISOLATED_RUNNER" ]; then
  echo "Brak skryptu izolowanego Ollama: $ISOLATED_RUNNER" >&2
  exit 1
fi

pick_port() {
  python3 - "$1" <<'PY'
import socket, sys
preferred = sys.argv[1]
if preferred:
    p = int(preferred)
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", p))
    print(p)
else:
    for candidate in (11435, 0):
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.bind(("127.0.0.1", candidate))
                print(s.getsockname()[1])
                sys.exit(0)
        except OSError:
            continue
    sys.exit(1)
PY
}

PORT="$(pick_port "$PORT")"

SESSION_DIR="$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/mathnotes-session-XXXXXX")"
chmod 700 "$SESSION_DIR"
TOKEN_FILE="$SESSION_DIR/bridge.token"
READY_FILE="$SESSION_DIR/bridge.ready"
OLLAMA_LOG="$SESSION_DIR/ollama-isolated.log"
OLLAMA_PID=""

cleanup() {
  local rc=$?
  if [ -n "$OLLAMA_PID" ] && kill -0 "$OLLAMA_PID" 2>/dev/null; then
    kill "$OLLAMA_PID" 2>/dev/null || true
    wait "$OLLAMA_PID" 2>/dev/null || true
  fi
  rm -rf "$SESSION_DIR"
  exit "$rc"
}
trap cleanup EXIT INT TERM

echo "[MathNotes] Uruchamianie izolowanego Ollama na 127.0.0.1:${PORT}..." >&2
bash "$ISOLATED_RUNNER" \
  --port "$PORT" \
  --token-file "$TOKEN_FILE" \
  --ready-file "$READY_FILE" \
  >"$OLLAMA_LOG" 2>&1 &
OLLAMA_PID=$!

for _ in $(seq 1 120); do
  if [ -f "$READY_FILE" ] && [ -f "$TOKEN_FILE" ]; then
    break
  fi
  if ! kill -0 "$OLLAMA_PID" 2>/dev/null; then
    echo "[MathNotes] Błąd uruchamiania izolowanego Ollama:" >&2
    cat "$OLLAMA_LOG" >&2 || true
    exit 1
  fi
  sleep 0.25
done

if [ ! -f "$READY_FILE" ]; then
  echo "[MathNotes] Przekroczono czas oczekiwania na gotowość izolowanego Ollama:" >&2
  cat "$OLLAMA_LOG" >&2 || true
  exit 1
fi

export MATHNOTES_OLLAMA_URL="http://127.0.0.1:${PORT}"
export MATHNOTES_OLLAMA_TOKEN_FILE="$TOKEN_FILE"
export MATHNOTES_OLLAMA_REQUIRE_ISOLATED="1"

echo "[MathNotes] Izolowany mostek gotowy: ${MATHNOTES_OLLAMA_URL} (wymagane wzajemne uwierzytelnienie HMAC)." >&2

if [ "$MODE" = "binary" ]; then
  if [ ! -x "$BINARY_PATH" ]; then
    echo "[MathNotes] Wskazane binarium nie istnieje lub nie ma uprawnień wykonywania: $BINARY_PATH" >&2
    exit 1
  fi
  "$BINARY_PATH"
elif [ "$MODE" = "auto" ] && [ -x "$REPO_ROOT/src-tauri/target/release/mathnotes" ]; then
  "$REPO_ROOT/src-tauri/target/release/mathnotes"
else
  cd "$REPO_ROOT"
  pnpm tauri dev
fi
