#!/usr/bin/env bash
# Runs local Ollama (`ollama serve`) inside an unprivileged Linux network
# namespace (`bwrap --unshare-net`) with read-only model weights and zero
# outbound internet/LAN connectivity, bridged strictly to host 127.0.0.1:11434
# over a private 0600 Unix domain socket.
#
# Usage:
#   bash tools/ocr/run-ollama-isolated.sh [--port 11434] [--verify-only]
#
# Security guarantees (enforced by the Linux kernel, no root required):
#   - `ollama serve` sees ONLY a private loopback interface (`lo`), zero LAN/WAN
#     routes (`ENETUNREACH` on any outbound IPv4/IPv6 attempt).
#   - `$HOME/.ollama/models` is mounted read-only (`--ro-bind`), preventing
#     silent weight modification or downloads inside the offline instance.
#   - Only GPU compute devices (`/dev/dri`, `/dev/kfd`) are exposed alongside
#     read-only system binaries/libraries.
set -euo pipefail

PORT="11434"
VERIFY_ONLY=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --port)
      PORT="$2"
      shift 2
      ;;
    --verify-only)
      VERIFY_ONLY=1
      shift
      ;;
    *)
      echo "Nieznana opcja: $1" >&2
      exit 2
      ;;
  esac
done

for bin in bwrap socat ollama; do
  if ! command -v "$bin" >/dev/null 2>&1; then
    echo "Brak wymaganego narzędzia: $bin" >&2
    exit 1
  fi
done

MODELS_DIR="${OLLAMA_MODELS:-$HOME/.ollama/models}"
if [ ! -d "$MODELS_DIR" ]; then
  echo "Brak katalogu wag modeli Ollama: $MODELS_DIR" >&2
  exit 1
fi

RUNTIME_DIR="$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/mathnotes-ollama-netns-XXXXXX")"
chmod 700 "$RUNTIME_DIR"
BRIDGE_SOCK="$RUNTIME_DIR/bridge.sock"
SANDBOX_HOME="$RUNTIME_DIR/home"
mkdir -p "$SANDBOX_HOME/.ollama" "$RUNTIME_DIR/tmp"
chmod 700 "$SANDBOX_HOME" "$RUNTIME_DIR/tmp"

BWRAP_ARGS=(
  --unshare-net
  --unshare-ipc
  --unshare-pid
  --die-with-parent
  --ro-bind /usr /usr
  --ro-bind /etc /etc
  --symlink usr/lib /lib
  --symlink usr/lib /lib64
  --symlink usr/bin /bin
  --symlink usr/bin /sbin
  --proc /proc
  --dev /dev
  --tmpfs /tmp
  --dir /var
  --bind "$RUNTIME_DIR" "$RUNTIME_DIR"
  --ro-bind "$MODELS_DIR" "$SANDBOX_HOME/.ollama/models"
  --setenv HOME "$SANDBOX_HOME"
  --setenv OLLAMA_MODELS "$SANDBOX_HOME/.ollama/models"
  --setenv OLLAMA_HOST "127.0.0.1:11434"
  --setenv OLLAMA_ORIGINS ""
  --setenv OLLAMA_NOPRUNE "1"
  --setenv OLLAMA_NO_CLOUD "1"
  --setenv TMPDIR "$RUNTIME_DIR/tmp"
  --unsetenv HTTP_PROXY
  --unsetenv HTTPS_PROXY
  --unsetenv ALL_PROXY
  --unsetenv http_proxy
  --unsetenv https_proxy
  --unsetenv all_proxy
)

# Expose GPU compute devices for AMD Radeon (ROCm/Vulkan) when present.
if [ -d /dev/dri ]; then
  BWRAP_ARGS+=(--dev-bind /dev/dri /dev/dri)
fi
if [ -e /dev/kfd ]; then
  BWRAP_ARGS+=(--dev-bind /dev/kfd /dev/kfd)
fi
if [ -d /sys ]; then
  BWRAP_ARGS+=(--ro-bind /sys /sys)
fi
if [ -d /opt/rocm ]; then
  BWRAP_ARGS+=(--ro-bind /opt/rocm /opt/rocm)
fi

cleanup() {
  if [ -n "${HOST_BRIDGE_PID:-}" ]; then
    kill "$HOST_BRIDGE_PID" 2>/dev/null || true
    wait "$HOST_BRIDGE_PID" 2>/dev/null || true
  fi
  if [ -n "${NS_PID:-}" ]; then
    kill "$NS_PID" 2>/dev/null || true
    wait "$NS_PID" 2>/dev/null || true
  fi
  rm -rf "$RUNTIME_DIR"
}
trap cleanup EXIT INT TERM

if [ "$VERIFY_ONLY" -eq 1 ]; then
  bwrap "${BWRAP_ARGS[@]}" /usr/bin/python3 -c '
import errno, os, socket, sys

# 1. Verify outbound internet IPv4 is blocked by kernel (ENETUNREACH)
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.settimeout(2.0)
try:
    s.connect(("1.1.1.1", 443))
    print("FAIL: outbound IPv4 connection unexpectedly succeeded!", file=sys.stderr)
    sys.exit(1)
except OSError as exc:
    assert exc.errno in (errno.ENETUNREACH, errno.EHOSTUNREACH, errno.EACCES), f"unexpected errno: {exc}"
    print(f"OK outbound IPv4 blocked by kernel: {os.strerror(exc.errno)} (errno={exc.errno})")
finally:
    s.close()

# 2. Verify outbound IPv6 is blocked by kernel (ENETUNREACH)
s6 = socket.socket(socket.AF_INET6, socket.SOCK_STREAM)
s6.settimeout(2.0)
try:
    s6.connect(("2606:4700:4700::1111", 443))
    print("FAIL: outbound IPv6 connection unexpectedly succeeded!", file=sys.stderr)
    sys.exit(1)
except OSError as exc:
    assert exc.errno in (errno.ENETUNREACH, errno.EHOSTUNREACH, errno.EACCES, errno.EADDRNOTAVAIL), f"unexpected errno: {exc}"
    print(f"OK outbound IPv6 blocked by kernel: {os.strerror(exc.errno)} (errno={exc.errno})")
finally:
    s6.close()

# 3. Verify private loopback works inside namespace
srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
srv.bind(("127.0.0.1", 0))
srv.listen(1)
port = srv.getsockname()[1]
cli = socket.create_connection(("127.0.0.1", port), timeout=2.0)
conn, _ = srv.accept()
cli.close(); conn.close(); srv.close()
print("OK private namespace loopback works")

# 4. Verify models directory is mounted read-only (EROFS)
models = os.environ["OLLAMA_MODELS"]
probe = os.path.join(models, ".mathnotes-ro-probe")
try:
    with open(probe, "wb") as f:
        f.write(b"x")
    os.unlink(probe)
    print("FAIL: models directory is writable!", file=sys.stderr)
    sys.exit(1)
except OSError as exc:
    assert exc.errno in (errno.EROFS, errno.EACCES, errno.EPERM), f"unexpected errno: {exc}"
    print(f"OK models directory is read-only: {os.strerror(exc.errno)} (errno={exc.errno})")

print("PASS OLLAMA NETWORK & RO-WEIGHTS ISOLATION")
'
  exit 0
fi

echo "Uruchamianie izolowanego Ollama (bwrap --unshare-net, wagi RO, mostek 127.0.0.1:${PORT})..." >&2

bwrap "${BWRAP_ARGS[@]}" /usr/bin/bash -c '
  set -euo pipefail
  BRIDGE_SOCK="$1"
  ollama serve &
  OLLAMA_PID=$!
  trap "kill $OLLAMA_PID 2>/dev/null || true; wait $OLLAMA_PID 2>/dev/null || true" EXIT INT TERM
  for _ in $(seq 1 80); do
    if python3 -c "import urllib.request; urllib.request.urlopen(\"http://127.0.0.1:11434/api/tags\", timeout=1)" >/dev/null 2>&1; then
      break
    fi
    sleep 0.25
  done
  exec socat "UNIX-LISTEN:${BRIDGE_SOCK},fork,mode=600" "TCP:127.0.0.1:11434"
' -- "$BRIDGE_SOCK" &
NS_PID=$!

for _ in $(seq 1 80); do
  if [ -S "$BRIDGE_SOCK" ]; then
    break
  fi
  if ! kill -0 "$NS_PID" 2>/dev/null; then
    echo "Izolowany proces Ollama zakończył się przed uruchomieniem mostka." >&2
    exit 1
  fi
  sleep 0.25
done

if [ ! -S "$BRIDGE_SOCK" ]; then
  echo "Przekroczono czas oczekiwania na gniazdo mostka izolowanego Ollama." >&2
  exit 1
fi

echo "Gotowe: izolowany Ollama dostępny wyłącznie na http://127.0.0.1:${PORT} (zero dostępu do sieci zewnętrznej)." >&2
socat "TCP-LISTEN:${PORT},bind=127.0.0.1,reuseaddr,fork" "UNIX-CONNECT:${BRIDGE_SOCK}" &
HOST_BRIDGE_PID=$!
sleep 0.2
if ! kill -0 "$HOST_BRIDGE_PID" 2>/dev/null; then
  echo "Błąd: port 127.0.0.1:${PORT} jest już zajęty. Użyj np. --port 11435 oraz MATHNOTES_OLLAMA_URL=http://127.0.0.1:11435." >&2
  exit 1
fi
wait "$HOST_BRIDGE_PID"
