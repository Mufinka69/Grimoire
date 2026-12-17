#!/usr/bin/env bash
# Launches MathNotes bound to a freshly started, network-isolated Ollama instance
# (`bwrap --unshare-net`, read-only weights, mutually authenticated loopback bridge)
# in a single command — no second terminal required.
#
# Usage:
#   bash tools/ocr/run-mathnotes-isolated.sh [--port PORT] [--dev | --release | --binary PATH]
#   bash tools/ocr/run-mathnotes-isolated.sh --check-binary PATH
#
# Executable selection safety:
#   In default (`auto`) mode, `src-tauri/target/release/mathnotes` is used ONLY if
#   it embeds the current MathNotes application build marker (never a stale build
#   or a `tests/desktop` IPC/CSP probe binary) and is at least as new as the source
#   tree; otherwise the launcher safely runs `pnpm tauri dev`.
#
# When MathNotes exits (or on Ctrl+C / SIGTERM), the isolated Ollama bridge and
# sandbox namespace are terminated and the private session token is wiped.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
ISOLATED_RUNNER="$SCRIPT_DIR/run-ollama-isolated.sh"
EXPECTED_MARKER="MATHNOTES_FRONTEND_KIND=app;SCHEMA_VERSION=10;IPC_OLLAMA_STATUS=1"

PORT=""
MODE="auto"
BINARY_PATH=""
CHECK_ONLY=""

while [ "$#" -gt 0 ]; do
  case "$1" in
    --port)
      if [ "$#" -lt 2 ] || [ -z "${2:-}" ]; then
        echo "Brak wartości dla opcji --port" >&2
        exit 2
      fi
      PORT="$2"
      shift 2
      ;;
    --dev)
      MODE="dev"
      shift
      ;;
    --release)
      MODE="release"
      shift
      ;;
    --binary)
      if [ "$#" -lt 2 ] || [ -z "${2:-}" ]; then
        echo "Brak ścieżki dla opcji --binary" >&2
        exit 2
      fi
      MODE="binary"
      BINARY_PATH="$2"
      shift 2
      ;;
    --check-binary)
      if [ "$#" -lt 2 ] || [ -z "${2:-}" ]; then
        echo "Brak ścieżki dla opcji --check-binary" >&2
        exit 2
      fi
      CHECK_ONLY="$2"
      shift 2
      ;;
    -h|--help)
      sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "Nieznana opcja: $1" >&2
      exit 2
      ;;
  esac
done

validate_binary() {
  local bin_path="$1"
  local check_freshness="$2"
  python3 - "$bin_path" "$REPO_ROOT" "$EXPECTED_MARKER" "$check_freshness" <<'PY'
import os
from pathlib import Path
import sys

bin_path = Path(sys.argv[1])
repo_root = Path(sys.argv[2])
expected_marker = sys.argv[3].encode("ascii")
check_freshness = sys.argv[4] == "1"

if not bin_path.is_file() or not os.access(bin_path, os.X_OK):
    print("brak wykonywalnego pliku binarnego")
    sys.exit(1)

data = bin_path.read_bytes()
is_elf = data.startswith(b"\x7fELF")

if not is_elf:
    print("plik nie jest natywnym binarium ELF (odrzucono skrypt lub nieznany format)")
    sys.exit(1)

if b"MATHNOTES_FRONTEND_KIND=probe;" in data:
    print("binarium zawiera testowy frontend sondy (Odbiór IPC i CSP / PDF probe), a nie aplikację MathNotes")
    sys.exit(1)

if expected_marker not in data:
    print("binarium pochodzi ze starszej wersji lub sondy testowej (brak aktualnego znacznika MathNotes / schema v10)")
    sys.exit(1)

if check_freshness:
    bin_mtime = bin_path.stat().st_mtime
    watch_paths = [
        repo_root / "index.html",
        repo_root / "package.json",
        repo_root / "src",
        repo_root / "src-tauri" / "Cargo.toml",
        repo_root / "src-tauri" / "Cargo.lock",
        repo_root / "src-tauri" / "build.rs",
        repo_root / "src-tauri" / "tauri.conf.json",
        repo_root / "src-tauri" / "src",
        repo_root / "src-tauri" / "migrations",
        repo_root / "src-tauri" / "capabilities",
    ]
    newest_path = None
    newest_mtime = 0.0
    for item in watch_paths:
        if item.is_file():
            mt = item.stat().st_mtime
            if mt > newest_mtime:
                newest_mtime, newest_path = mt, item
        elif item.is_dir():
            for root, _dirs, files in os.walk(item):
                for name in files:
                    fp = Path(root) / name
                    mt = fp.stat().st_mtime
                    if mt > newest_mtime:
                        newest_mtime, newest_path = mt, fp
    if newest_path is not None and newest_mtime > bin_mtime + 1.0:
        rel = newest_path.relative_to(repo_root)
        print(f"binarium jest starsze niż zmieniony plik źródłowy ({rel})")
        sys.exit(1)

print("ok")
sys.exit(0)
PY
}

if [ -n "$CHECK_ONLY" ]; then
  if reason="$(validate_binary "$CHECK_ONLY" 1)"; then
    echo "OK: $CHECK_ONLY ($EXPECTED_MARKER)"
    exit 0
  else
    echo "REJECT: $CHECK_ONLY — $reason" >&2
    exit 1
  fi
fi

if [ ! -f "$ISOLATED_RUNNER" ]; then
  echo "Brak skryptu izolowanego Ollama: $ISOLATED_RUNNER" >&2
  exit 1
fi

RELEASE_BIN="$REPO_ROOT/src-tauri/target/release/mathnotes"
SELECTED_EXEC=""

if [ "$MODE" = "binary" ]; then
  if ! reason="$(validate_binary "$BINARY_PATH" 0)"; then
    echo "[MathNotes] Odrzucono wskazane binarium ($BINARY_PATH): $reason" >&2
    exit 1
  fi
  SELECTED_EXEC="$BINARY_PATH"
elif [ "$MODE" = "release" ]; then
  if ! reason="$(validate_binary "$RELEASE_BIN" 1)"; then
    echo "[MathNotes] Binarium release ($RELEASE_BIN) nie przeszło weryfikacji: $reason" >&2
    echo "[MathNotes] Zbuduj aktualne wydanie: pnpm build && pnpm tauri build --no-bundle -- --locked" >&2
    exit 1
  fi
  SELECTED_EXEC="$RELEASE_BIN"
elif [ "$MODE" = "auto" ]; then
  if [ -x "$RELEASE_BIN" ]; then
    if reason="$(validate_binary "$RELEASE_BIN" 1)"; then
      SELECTED_EXEC="$RELEASE_BIN"
    else
      echo "[MathNotes] Pominięto nieaktualne lub testowe binarium release ($RELEASE_BIN): $reason." >&2
      echo "[MathNotes] Uruchamianie aktualnej wersji aplikacji przez pnpm tauri dev..." >&2
    fi
  fi
fi

pick_port() {
  python3 - "$1" <<'PY'
import socket, sys
preferred = sys.argv[1]
if preferred:
    p = int(preferred)
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind(("127.0.0.1", p))
    print(p)
else:
    for candidate in (11435, 0):
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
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
APP_PID=""

cleanup() {
  local rc=$?
  if [ -n "$APP_PID" ] && kill -0 "$APP_PID" 2>/dev/null; then
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
  fi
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

if [ -n "$SELECTED_EXEC" ]; then
  echo "[MathNotes] Uruchamianie zweryfikowanego pliku wykonywalnego: $SELECTED_EXEC" >&2
  "$SELECTED_EXEC" &
  APP_PID=$!
  wait "$APP_PID"
else
  cd "$REPO_ROOT"
  pnpm tauri dev &
  APP_PID=$!
  wait "$APP_PID"
fi
