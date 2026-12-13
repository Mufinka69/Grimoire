#!/usr/bin/env python3
"""Authenticated, allowlisted loopback HTTP bridge to an isolated Ollama Unix socket.

Security properties:
- Binds exclusively to literal 127.0.0.1:<port>.
- Requires per-session 256-bit shared token in `X-MathNotes-Bridge-Token`
  (constant-time comparison), blocking unrelated local users/processes.
- Provides mutual authentication via `X-MathNotes-Bridge-Proof`
  = HMAC-SHA256(token, "mathnotes-isolated-ollama-v1:" + X-MathNotes-Bridge-Nonce),
  proving to MathNotes that it is talking to the isolated bwrap bridge and NOT
  an unisolated system Ollama daemon.
- Rejects any request carrying an `Origin` header (anti-CSRF/browser access)
  and validates exact `Host: 127.0.0.1:<port>` (anti-DNS-rebinding).
- Strictly allowlists only `GET /api/tags`, `POST /api/show`, and `POST /api/chat`.
  Blocks `/api/pull`, `/api/push`, `/api/create`, `/api/delete`, `/api/generate`, etc.
- Bounds request body size (16 MiB) and concurrent connections (8).
- Streams response chunks incrementally and closes the upstream Unix socket
  immediately if the client disconnects (propagating cancellation).
"""

import argparse
import hashlib
import hmac
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
import re
import signal
import socket
import stat
import sys
import threading

MAX_BODY_BYTES = 16 * 1024 * 1024
MAX_CONCURRENT = 8
NONCE_RE = re.compile(r"^[A-Za-z0-9_-]{16,128}$")
ALLOWED_ROUTES = {
    ("GET", "/api/tags"),
    ("POST", "/api/show"),
    ("POST", "/api/chat"),
}


class UnixHTTPConnection(http.client.HTTPConnection):
    def __init__(self, unix_socket_path: str, timeout: float = 190.0):
        super().__init__("127.0.0.1", 11434, timeout=timeout)
        self._unix_socket_path = unix_socket_path

    def connect(self) -> None:
        sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        sock.settimeout(self.timeout)
        sock.connect(self._unix_socket_path)
        self.sock = sock


def load_private_token(path: str) -> str:
    st = os.lstat(path)
    if not stat.S_ISREG(st.st_mode):
        raise ValueError(f"Token file is not a regular file: {path}")
    if st.st_uid != os.getuid():
        raise ValueError(f"Token file is not owned by current user: {path}")
    if (st.st_mode & 0o077) != 0:
        raise ValueError(f"Token file permissions are too open (require 0600): {path}")
    with open(path, "r", encoding="ascii") as fh:
        token = fh.read().strip()
    if len(token) < 32:
        raise ValueError("Bridge token must be at least 32 characters")
    return token


def compute_proof(token: str, nonce: str) -> str:
    msg = f"mathnotes-isolated-ollama-v1:{nonce}".encode("ascii")
    return hmac.new(token.encode("ascii"), msg, hashlib.sha256).hexdigest()


class IsolatedBridgeServer(ThreadingHTTPServer):
    allow_reuse_address = True
    daemon_threads = True

    def __init__(self, server_address, handler_cls, unix_socket: str, token: str, port: int):
        self.unix_socket = unix_socket
        self.token = token
        self.expected_host = f"127.0.0.1:{port}"
        self.conn_semaphore = threading.BoundedSemaphore(MAX_CONCURRENT)
        super().__init__(server_address, handler_cls)


class IsolatedBridgeHandler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, format: str, *args) -> None:  # noqa: A002
        # Never log tokens, prompts, or image metadata.
        return

    def _reject(self, status: int, message: str, proof: str | None = None) -> None:
        body = (message + "\n").encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("Connection", "close")
        if proof is not None:
            self.send_header("X-MathNotes-Bridge-Proof", proof)
        self.end_headers()
        self.wfile.write(body)
        self.close_connection = True

    def _handle_proxy(self, method: str) -> None:
        server: IsolatedBridgeServer = self.server  # type: ignore[assignment]
        if not server.conn_semaphore.acquire(blocking=False):
            self._reject(503, "Bridge concurrency limit reached")
            return
        try:
            self._proxy_inner(method, server)
        finally:
            server.conn_semaphore.release()

    def _proxy_inner(self, method: str, server: IsolatedBridgeServer) -> None:
        # 1. Block browser/CORS/CSRF requests unconditionally.
        if self.headers.get("Origin") is not None:
            self._reject(403, "Origin header is forbidden on isolated Ollama bridge")
            return

        # 2. Enforce literal 127.0.0.1:<port> Host header (anti-DNS-rebinding).
        host = (self.headers.get("Host") or "").strip()
        if host != server.expected_host:
            self._reject(403, "Invalid Host header")
            return

        # 3. Verify per-session shared token in constant time.
        provided_token = (self.headers.get("X-MathNotes-Bridge-Token") or "").strip()
        if not provided_token or not hmac.compare_digest(provided_token, server.token):
            self._reject(403, "Missing or invalid bridge authentication token")
            return

        # 4. Compute mutual authentication proof when nonce is valid.
        nonce = (self.headers.get("X-MathNotes-Bridge-Nonce") or "").strip()
        if not NONCE_RE.match(nonce):
            self._reject(400, "Missing or invalid bridge nonce")
            return
        proof = compute_proof(server.token, nonce)

        # 5. Strict (method, path) allowlist — strip query/fragment rejection.
        if (method, self.path) not in ALLOWED_ROUTES:
            self._reject(403, "Endpoint not permitted by isolated Ollama bridge", proof=proof)
            return

        # 6. Read bounded request body (reject chunked request encoding).
        if self.headers.get("Transfer-Encoding") is not None:
            self._reject(400, "Chunked request bodies are not supported", proof=proof)
            return

        body = b""
        if method == "POST":
            raw_len = self.headers.get("Content-Length")
            if raw_len is None:
                self._reject(411, "Content-Length required", proof=proof)
                return
            try:
                content_length = int(raw_len.strip())
            except ValueError:
                self._reject(400, "Invalid Content-Length", proof=proof)
                return
            if content_length < 0 or content_length > MAX_BODY_BYTES:
                self._reject(413, "Request body exceeds bridge limit", proof=proof)
                return
            if content_length > 0:
                body = self.rfile.read(content_length)
                if len(body) != content_length:
                    self._reject(400, "Incomplete request body", proof=proof)
                    return

        # 7. Forward over private 0600 Unix socket to bwrap-isolated Ollama.
        upstream = UnixHTTPConnection(server.unix_socket, timeout=190.0)
        try:
            fwd_headers = {"Host": "127.0.0.1:11434"}
            content_type = self.headers.get("Content-Type")
            if content_type:
                fwd_headers["Content-Type"] = content_type
            if method == "POST":
                fwd_headers["Content-Length"] = str(len(body))
            upstream.request(method, self.path, body=body if method == "POST" else None, headers=fwd_headers)
            resp = upstream.getresponse()

            self.send_response(resp.status)
            resp_ct = resp.getheader("Content-Type")
            if resp_ct:
                self.send_header("Content-Type", resp_ct)
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-MathNotes-Bridge-Proof", proof)
            self.send_header("Connection", "close")
            self.close_connection = True

            resp_cl = resp.getheader("Content-Length")
            is_chunked = (resp.getheader("Transfer-Encoding") or "").lower() == "chunked"
            if resp_cl is not None and not is_chunked:
                self.send_header("Content-Length", resp_cl)
                self.end_headers()
                while True:
                    chunk = resp.read(16384)
                    if not chunk:
                        break
                    self.wfile.write(chunk)
                    self.wfile.flush()
            else:
                self.send_header("Transfer-Encoding", "chunked")
                self.end_headers()
                while True:
                    # Read incrementally so NDJSON tokens stream immediately.
                    chunk = resp.read1(8192) if hasattr(resp, "read1") else resp.read(8192)
                    if not chunk:
                        break
                    self.wfile.write(f"{len(chunk):x}\r\n".encode("ascii"))
                    self.wfile.write(chunk)
                    self.wfile.write(b"\r\n")
                    self.wfile.flush()
                self.wfile.write(b"0\r\n\r\n")
                self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError):
            # Client cancelled / closed TCP socket; closing upstream propagates cancel to Ollama.
            return
        except OSError:
            try:
                self._reject(502, "Isolated Ollama backend unavailable", proof=proof)
            except OSError:
                pass
        finally:
            upstream.close()

    def do_GET(self) -> None:
        self._handle_proxy("GET")

    def do_POST(self) -> None:
        self._handle_proxy("POST")

    def do_PUT(self) -> None:
        self._handle_proxy("PUT")

    def do_DELETE(self) -> None:
        self._handle_proxy("DELETE")

    def do_HEAD(self) -> None:
        self._handle_proxy("HEAD")

    def do_OPTIONS(self) -> None:
        self._handle_proxy("OPTIONS")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--unix-socket", required=True)
    parser.add_argument("--token-file", required=True)
    parser.add_argument("--ready-file", default="")
    args = parser.parse_args()

    if not (1 <= args.port <= 65535):
        print(f"Nieprawidłowy port: {args.port}", file=sys.stderr)
        return 2

    token = load_private_token(args.token_file)
    try:
        server = IsolatedBridgeServer(
            ("127.0.0.1", args.port),
            IsolatedBridgeHandler,
            unix_socket=args.unix_socket,
            token=token,
            port=args.port,
        )
    except OSError as exc:
        print(
            f"Błąd: nie można uruchomić mostka na 127.0.0.1:{args.port} ({exc}).",
            file=sys.stderr,
        )
        return 1

    def shutdown_handler(_signum, _frame):
        threading.Thread(target=server.shutdown, daemon=True).start()

    signal.signal(signal.SIGTERM, shutdown_handler)
    signal.signal(signal.SIGINT, shutdown_handler)

    if args.ready_file:
        with open(args.ready_file, "w", encoding="ascii") as fh:
            fh.write(f"http://127.0.0.1:{args.port}\n")

    try:
        server.serve_forever(poll_interval=0.25)
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
