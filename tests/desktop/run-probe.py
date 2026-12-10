"""Verify the release IPC probe under Xvfb with a private D-Bus session."""
import argparse
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import tempfile
from threading import Thread
import time
from urllib.request import urlopen

import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

PROBE_URL = "http://127.0.0.1:19424/probe.svg"


@contextmanager
def control_server():
    requests = []

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            requests.append(self.path)
            self.send_response(200)
            self.send_header("Content-Type", "image/svg+xml")
            self.end_headers()
            self.wfile.write(b'<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>')

    with ThreadingHTTPServer(("127.0.0.1", 19424), Handler) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            with urlopen(PROBE_URL, timeout=5) as response:
                assert b"<svg" in response.read(), "Control HTTP request failed"
            yield requests
        finally:
            server.shutdown()


def accessible_text(node):
    if node is None:
        return
    yield node.get_name() or ""
    if "Text" in node.get_interfaces():
        yield Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node)) or ""
    for index in range(node.get_child_count()):
        yield from accessible_text(node.get_child_at_index(index))


def run(binary):
    with control_server() as requests, tempfile.TemporaryDirectory(prefix="mathnotes-ipc-") as data:
        env = dict(os.environ, XDG_DATA_HOME=data, GTK_MODULES="gail:atk-bridge")
        process = subprocess.Popen([binary], env=env)
        try:
            deadline = time.monotonic() + 15
            report = ""
            while process.poll() is None and time.monotonic() < deadline:
                report = "\n".join(accessible_text(Atspi.get_desktop(0)))
                if "PASS P1" in report or "FAIL " in report:
                    break
                time.sleep(.15)
            assert "PASS P1" in report, report
            assert requests == ["/probe.svg"], requests
            for line in dict.fromkeys(report.splitlines()):
                if line.startswith(("OK ", "PASS ")):
                    print(line)
            print("HTTP: jedno żądanie kontrolne, zero żądań z webview.")
        finally:
            process.terminate()
            process.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    run(parser.parse_args().binary.resolve())
