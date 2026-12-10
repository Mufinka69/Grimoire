"""Exercise the PDF release probe, including GTK selection, under Xvfb."""
import argparse
import os
from pathlib import Path
import subprocess as sp
import tempfile
import time

from editor_flow import Atspi, click, descendants, find, key, paste, pause, until


def report():
    for node in descendants(Atspi.get_desktop(0)):
        if node.get_role_name() == "status bar" and "Text" in node.get_interfaces():
            text = Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node))
            if text and text.startswith("START"):
                return text
    return ""


def enabled(name):
    node = find(name, "button")
    return node is not None and node.get_state_set().contains(Atspi.StateType.SENSITIVE)


def choose_file(button, path):
    click(button, "button")
    until(lambda: find("Importuj", "push button") or find("Importuj", "button")
          or find("Importuj PDF", "file chooser"), "GTK file chooser did not open")
    key("ctrl+l")
    paste(str(path))
    key("Return")
    pause(.4)
    accept = find("Importuj", "push button") or find("Importuj", "button")
    if accept and accept.get_state_set().contains(Atspi.StateType.SENSITIVE):
        accept.do_action(0)


def wait_for_line(expected, seconds=15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        progress = report()
        if "FAIL " in progress:
            raise AssertionError(progress)
        if expected in progress:
            return progress
        pause(.15)
    raise AssertionError(f"Missing status {expected}: {report()}")


def run(binary, fixtures):
    with tempfile.TemporaryDirectory(prefix="mathnotes-pdf-probe-") as data:
        env = dict(os.environ, XDG_DATA_HOME=data, GTK_MODULES="gail:atk-bridge")
        process = sp.Popen([binary], env=env)
        try:
            wait_for_line("OK pamięć:")
            until(lambda: enabled("Importuj książkę"), "Book button disabled")
            choose_file("Importuj książkę", fixtures / "ksiazka.pdf")
            wait_for_line("OK T20 partie:", 120)
            until(lambda: enabled("Importuj skan"), "Scan button disabled")
            choose_file("Importuj skan", fixtures / "skan.pdf")
            print(wait_for_line("PASS T17 T20", 30))
        finally:
            process.terminate()
            process.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("fixtures", type=Path)
    args = parser.parse_args()
    run(args.binary.resolve(), args.fixtures.resolve())
