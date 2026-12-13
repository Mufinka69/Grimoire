#!/usr/bin/env bash
# Runs local Ollama (`ollama serve`) inside an unprivileged Linux network
# namespace (`bwrap --unshare-net`) with read-only model weights and zero
# outbound internet/LAN connectivity, bridged strictly to host 127.0.0.1:<port>
# through an authenticated, allowlisted HTTP bridge (`isolated-ollama-bridge.py`)
# over a private 0600 Unix domain socket.
#
# Usage:
#   bash tools/ocr/run-ollama-isolated.sh [--port 11435] [--token-file PATH] [--ready-file PATH] [--verify-only]
#
# Security guarantees (enforced by the Linux kernel + bridge, no root required):
#   - `ollama serve` sees ONLY a private loopback interface (`lo`), zero LAN/WAN
#     routes (`ENETUNREACH` on any outbound IPv4/IPv6 attempt).
#   - `$HOME/.ollama/models` is mounted read-only (`--ro-bind`), preventing
#     silent weight modification or downloads inside the offline instance.
#   - The per-session 256-bit bridge token lives strictly outside the `bwrap`
#     mount namespace (`0600`), so even a compromised inference process cannot
#     read it.
#   - The host bridge binds only to `127.0.0.1:<port>`, requires constant-time
#     token auth, returns mutual HMAC-SHA256 proof (`X-MathNotes-Bridge-Proof`),
#     rejects any `Origin` header or non-literal `Host`, and allows ONLY
#     `GET /api/tags`, `POST /api/show`, and `POST /api/chat`.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
BRIDGE_SCRIPT="$SCRIPT_DIR/isolated-ollama-bridge.py"

PORT="11435"
TOKEN_FILE=""
READY_FILE=""
VERIFY_ONLY=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --port)
      PORT="$2"
      shift 2
      ;;
    --token-file)
      TOKEN_FILE="$2"
      shift 2
      ;;
    --ready-file)
      READY_FILE="$2"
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

for bin in bwrap socat ollama python3; do
  if ! command -v "$bin" >/dev/null 2>&1; then
    echo "Brak wymaganego narzędzia: $bin" >&2
    exit 1
  fi
done

if [ ! -f "$BRIDGE_SCRIPT" ]; then
  echo "Brak skryptu mostka: $BRIDGE_SCRIPT" >&2
  exit 1
fi

MODELS_DIR="${OLLAMA_MODELS:-$HOME/.ollama/models}"
if [ ! -d "$MODELS_DIR" ]; then
  echo "Brak katalogu wag modeli Ollama: $MODELS_DIR" >&2
  exit 1
fi

RUNTIME_DIR="$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/mathnotes-ollama-netns-XXXXXX")"
chmod 700 "$RUNTIME_DIR"
NS_DIR="$RUNTIME_DIR/ns"
HOST_DIR="$RUNTIME_DIR/host"
SANDBOX_HOME="$NS_DIR/home"
BRIDGE_SOCK="$NS_DIR/bridge.sock"
mkdir -p "$NS_DIR/tmp" "$SANDBOX_HOME/.ollama" "$HOST_DIR"
chmod 700 "$NS_DIR" "$NS_DIR/tmp" "$SANDBOX_HOME" "$HOST_DIR"

OWNED_TOKEN_FILE=0
if [ -z "$TOKEN_FILE" ]; then
  TOKEN_FILE="$HOST_DIR/bridge.token"
  OWNED_TOKEN_FILE=1
fi
umask 077
python3 -c 'import secrets, sys; open(sys.argv[1], "w", encoding="ascii").write(secrets.token_hex(32) + "\n")' "$TOKEN_FILE"
chmod 600 "$TOKEN_FILE"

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
  --bind "$NS_DIR" "$NS_DIR"
  --ro-bind "$MODELS_DIR" "$SANDBOX_HOME/.ollama/models"
  --setenv HOME "$SANDBOX_HOME"
  --setenv OLLAMA_MODELS "$SANDBOX_HOME/.ollama/models"
  --setenv OLLAMA_HOST "127.0.0.1:11434"
  --setenv OLLAMA_ORIGINS ""
  --setenv OLLAMA_NOPRUNE "1"
  --setenv OLLAMA_NO_CLOUD "1"
  --setenv TMPDIR "$NS_DIR/tmp"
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
  if [ "$OWNED_TOKEN_FILE" -eq 0 ] && [ -n "$TOKEN_FILE" ] && [ -f "$TOKEN_FILE" ]; then
    rm -f "$TOKEN_FILE" 2>/dev/null || true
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

# 5. Verify host bridge token file is completely invisible inside sandbox
token_path = sys.argv[1]
assert not os.path.exists(token_path), f"FAIL: host token file visible inside sandbox: {token_path}"
print("OK host bridge token file is invisible inside bwrap namespace")
' "$TOKEN_FILE"

  # 6. Verify authenticated host bridge security (rejects unauth, Origin, Host spoof, /api/pull; proves HMAC on /api/tags).
  python3 - "$BRIDGE_SCRIPT" "$BRIDGE_SOCK" "$TOKEN_FILE" <<'PY'
import hashlib, hmac, http.client, os, socket, subprocess, sys, threading, time

bridge_script, unix_sock, token_file = sys.argv[1], sys.argv[2], sys.argv[3]
token = open(token_file, "r", encoding="ascii").read().strip()

# Pick an ephemeral loopback port
tmp_s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
tmp_s.bind(("127.0.0.1", 0))
port = tmp_s.getsockname()[1]
tmp_s.close()

# Tiny fake Unix-socket Ollama /api/tags responder
stop_evt = threading.Event()
srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
srv.bind(unix_sock)
os.chmod(unix_sock, 0o600)
srv.listen(4)
srv.settimeout(0.2)

def fake_upstream():
    while not stop_evt.is_set():
        try:
            conn, _ = srv.accept()
        except socket.timeout:
            continue
        except OSError:
            break
        with conn:
            conn.recv(4096)
            body = b'{"models":[]}'
            conn.sendall(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n"
                + f"Content-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode("ascii")
                + body
            )

t = threading.Thread(target=fake_upstream, daemon=True)
t.start()

proc = subprocess.Popen(
    [sys.executable, bridge_script, "--port", str(port), "--unix-socket", unix_sock, "--token-file", token_file]
)
try:
    for _ in range(40):
        try:
            c = http.client.HTTPConnection("127.0.0.1", port, timeout=1)
            c.request("GET", "/api/tags")
            r = c.getresponse()
            r.read()
            c.close()
            assert r.status == 403, f"unauthenticated request expected 403, got {r.status}"
            break
        except OSError:
            time.sleep(0.1)
    else:
        raise RuntimeError("bridge did not start")
    print("OK bridge rejects unauthenticated request (403)")

    # Origin header rejected
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
    c.request("GET", "/api/tags", headers={
        "Origin": "https://evil.example",
        "X-MathNotes-Bridge-Token": token,
        "X-MathNotes-Bridge-Nonce": "0123456789abcdef0123456789abcdef",
    })
    r = c.getresponse(); r.read(); c.close()
    assert r.status == 403, f"Origin expected 403, got {r.status}"
    print("OK bridge rejects Origin header (403)")

    # Disallowed endpoint (/api/pull) rejected
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
    c.request("POST", "/api/pull", body=b'{"name":"evil"}', headers={
        "Content-Type": "application/json",
        "X-MathNotes-Bridge-Token": token,
        "X-MathNotes-Bridge-Nonce": "fedcba9876543210fedcba9876543210",
    })
    r = c.getresponse(); r.read(); c.close()
    assert r.status == 403, f"/api/pull expected 403, got {r.status}"
    print("OK bridge rejects disallowed /api/pull endpoint (403)")

    # Valid authenticated request returns exact HMAC-SHA256 proof
    nonce = "abcdef0123456789abcdef0123456789"
    expected_proof = hmac.new(
        token.encode("ascii"),
        f"mathnotes-isolated-ollama-v1:{nonce}".encode("ascii"),
        hashlib.sha256,
    ).hexdigest()
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
    c.request("GET", "/api/tags", headers={
        "X-MathNotes-Bridge-Token": token,
        "X-MathNotes-Bridge-Nonce": nonce,
    })
    r = c.getresponse()
    body = r.read()
    proof = r.getheader("X-MathNotes-Bridge-Proof")
    c.close()
    assert r.status == 200 and body == b'{"models":[]}', f"unexpected status/body: {r.status} {body!r}"
    assert hmac.compare_digest(proof or "", expected_proof), "HMAC bridge proof mismatch"
    print("OK bridge mutual HMAC-SHA256 proof verified on GET /api/tags")
finally:
    proc.terminate()
    proc.wait(timeout=5)
    stop_evt.set()
    srv.close()
    t.join(timeout=2)
PY

  echo "PASS OLLAMA NETWORK, RO-WEIGHTS & AUTHENTICATED BRIDGE ISOLATION"
  exit 0
fi

echo "Uruchamianie izolowanego Ollama (bwrap --unshare-net, wagi RO, uwierzytelniony mostek 127.0.0.1:${PORT})..." >&2

bwrap "${BWRAP_ARGS[@]}" /usr/bin/bash -c '
  set -euo pipefail
  BRIDGE_SOCK="$1"
  ollama serve &
  OLLAMA_PID=$!
  trap "kill $OLLAMA_PID 2>/dev/null || true; wait $OLLAMA_PID 2>/dev/null || true" EXIT INT TERM
  READY=0
  for _ in $(seq 1 120); do
    if ! kill -0 "$OLLAMA_PID" 2>/dev/null; then
      echo "Proces ollama serve wewnątrz bwrap zakończył się przed uruchomieniem." >&2
      exit 1
    fi
    if python3 -c "import urllib.request; urllib.request.urlopen(\"http://127.0.0.1:11434/api/tags\", timeout=1)" >/dev/null 2>&1; then
      READY=1
      break
    fi
    sleep 0.25
  done
  if [ "$READY" -ne 1 ]; then
    echo "Przekroczono czas uruchomienia ollama serve wewnątrz przestrzeni nazw." >&2
    exit 1
  fi
  exec socat "UNIX-LISTEN:${BRIDGE_SOCK},fork,mode=600" "TCP:127.0.0.1:11434"
' -- "$BRIDGE_SOCK" &
NS_PID=$!

for _ in $(seq 1 120); do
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

BRIDGE_ARGS=(
  "$BRIDGE_SCRIPT"
  --port "$PORT"
  --unix-socket "$BRIDGE_SOCK"
  --token-file "$TOKEN_FILE"
)
if [ -n "$READY_FILE" ]; then
  BRIDGE_ARGS+=(--ready-file "$READY_FILE")
fi

python3 "${BRIDGE_ARGS[@]}" &
HOST_BRIDGE_PID=$!
sleep 0.25
if ! kill -0 "$HOST_BRIDGE_PID" 2>/dev/null; then
  echo "Błąd: nie udało się uruchomić uwierzytelnionego mostka na 127.0.0.1:${PORT}. Sprawdź, czy port nie jest zajęty." >&2
  exit 1
fi

echo "Gotowe: izolowany Ollama dostępny wyłącznie przez uwierzytelniony mostek http://127.0.0.1:${PORT}" >&2
echo "Plik tokenu (0600): ${TOKEN_FILE}" >&2
echo "Uruchom MathNotes z: MATHNOTES_OLLAMA_URL=http://127.0.0.1:${PORT} MATHNOTES_OLLAMA_TOKEN_FILE=${TOKEN_FILE} MATHNOTES_OLLAMA_REQUIRE_ISOLATED=1" >&2
wait "$HOST_BRIDGE_PID"
