"""Exercise the release editor in an isolated X11 session through AT-SPI and GTK."""
import argparse
import ctypes as c
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import tempfile
import time

import gi
gi.require_version("Atspi", "2.0")
gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Atspi, Gdk, GLib, Gtk

TITLE = "Suma szeregu geometrycznego"
FOLDER = "Analiza matematyczna"
SOURCE = r"""Rozważmy ciąg o pierwszym wyrazie $a_1$ i ilorazie $q$.

Suma częściowa
Dla $q \ne 1$ suma pierwszych $n$ wyrazów wynosi
\[
S_n = a_1\frac{1-q^n}{1-q}.
\]

Granica ciągu sum
Jeżeli $|q|<1$, to $q^n\to 0$. Otrzymujemy zatem
\[
\sum_{k=0}^{\infty} a_1 q^k = \frac{a_1}{1-q}.
\]"""


def pause(seconds):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        while GLib.MainContext.default().iteration(False):
            pass
        time.sleep(0.01)


def until(test, message):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        result = test()
        if result:
            return result
        pause(0.08)
    raise AssertionError(message)


def descendants(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from descendants(child)


def find(name, role=None, prefix=False):
    for app in Atspi.get_desktop(0):
        if app.get_name() != "mathnotes":
            continue
        for node in descendants(app):
            title = node.get_name() or ""
            if (title.startswith(name) if prefix else title == name) and (not role or node.get_role_name() == role):
                return node
    return None


def control(name, role=None, prefix=False):
    return until(lambda: find(name, role, prefix), f"Missing {role or 'control'}: {name}")


def click(name, role=None, prefix=False):
    node = control(name, role, prefix)
    if not node.do_action(0):
        raise AssertionError(f"Cannot activate {name}")
    pause(0.12)


def key(value):
    sp.run(["xdotool", "key", "--clearmodifiers", value], check=True)


def paste(text):
    clipboard = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    clipboard.set_text(text, -1)
    key("ctrl+v")
    pause(.15)


def focus(name):
    node = until(lambda: find(name, "entry") or find(name, "text"), f"Missing editable control: {name}")
    bounds = node.get_extents(Atspi.CoordType.SCREEN)
    if bounds.width < 1 or bounds.height < 1:
        raise AssertionError(f"Invisible control: {name}")
    sp.run(["xdotool", "mousemove", str(bounds.x + bounds.width // 2),
            str(bounds.y + min(8, bounds.height // 2)), "click", "1"], check=True)
    pause(.12)

def enter_text(name, text):
    focus(name)
    paste(text)

    def matches():
        entry = find(name, "entry")
        return entry and Atspi.Text.get_text(entry, 0, Atspi.Text.get_character_count(entry)) == text

    until(matches, f"Missing complete input: {name}")



def request_close(window_id):
    # A bare Xvfb has no window manager to translate _NET_CLOSE_WINDOW.
    # Send the same WM_DELETE_WINDOW ClientMessage GTK receives from a window manager.
    class ClientMessage(c.Structure):
        _fields_ = [
            ("type", c.c_int), ("serial", c.c_ulong), ("send_event", c.c_int),
            ("display", c.c_void_p), ("window", c.c_ulong), ("message_type", c.c_ulong),
            ("format", c.c_int), ("data", c.c_long * 5),
        ]

    x11 = c.CDLL("libX11.so.6")
    x11.XOpenDisplay.argtypes = [c.c_char_p]
    x11.XOpenDisplay.restype = c.c_void_p
    x11.XInternAtom.argtypes = [c.c_void_p, c.c_char_p, c.c_int]
    x11.XInternAtom.restype = c.c_ulong
    x11.XSendEvent.argtypes = [c.c_void_p, c.c_ulong, c.c_int, c.c_long, c.c_void_p]
    x11.XCloseDisplay.argtypes = [c.c_void_p]
    display = x11.XOpenDisplay(None)
    if not display:
        raise AssertionError("X11 display unavailable")
    try:
        protocols = x11.XInternAtom(display, b"WM_PROTOCOLS", 0)
        delete = x11.XInternAtom(display, b"WM_DELETE_WINDOW", 0)
        window = int(window_id)
        event = (c.c_long * 24)()  # XEvent union backing storage.
        message = ClientMessage.from_buffer(event)
        message.type, message.display, message.window = 33, display, window  # ClientMessage
        message.message_type, message.format, message.data[0] = protocols, 32, delete
        if not x11.XSendEvent(display, window, 0, 0, c.byref(event)):
            raise AssertionError("X11 did not accept close request")
    finally:
        x11.XCloseDisplay(display)

def open_library():
    if not find("Nowy folder", "button"):
        click("Biblioteka", "button")


def run(binary, images, data):
    env = dict(os.environ, XDG_DATA_HOME=str(data), GTK_MODULES="gail:atk-bridge")
    app = sp.Popen([binary], env=env)
    database = data / "com.mathnotes.app/profile/profile.sqlite3"

    def scalar(sql):
        with sqlite3.connect(f"file:{database}?mode=ro", uri=True) as db:
            row = db.execute(sql, (TITLE,)).fetchone()
            return row[0] if row else None

    body = "SELECT latex FROM notes JOIN note_working_copies ON id=note_id WHERE title=?"
    count = "SELECT count(*) FROM notes JOIN note_revisions ON id=note_id WHERE title=?"

    def window():
        result = sp.run(["xdotool", "search", "--onlyvisible", "--name", "^mathnotes$"], capture_output=True, text=True)
        return result.stdout.strip().splitlines()[-1] if result.returncode == 0 else None

    def screenshot(name):
        pause(.4)
        sp.run(["import", "-window", window(), str(images / name)], check=True)

    try:
        until(lambda: find("Biblioteka", "button"), "No app window")
        sp.run(["xdotool", "windowfocus", until(window, "No visible X11 window")], check=True)
        open_library()
        click("Nowy folder")
        enter_text("Nazwa folderu", FOLDER)
        click("Utwórz", "button")
        assert find("W górę", "button") is None, "ArrowUp button should be removed in v10.3.1"
        click("Biblioteka", "button")
        if not find("Wszystkie pliki", "button"):
            click("Biblioteka", "button")
        click("Wszystkie pliki", "button")
        control(FOLDER, "button")
        click("Nowa notatka", "button")
        enter_text("Tytuł nowej notatki", TITLE)
        click("Utwórz", "button")
        control("Historia", "button")
        assert find("Tytuł i folder", "button") is None, "Redundant Tytuł i folder form should be removed"
        focus("Źródło LaTeX")
        paste(SOURCE)
        until(lambda: scalar(body) == SOURCE, "Autosave did not persist exact UTF-8")
        assert scalar(count) == 0
        key("ctrl+s")
        until(lambda: scalar(count) == 1, "Ctrl+S checkpoint missing")
        click("Plik")
        click("Zapisz", prefix=True)
        assert scalar(count) == 1
        # Move note via library context menu ("Przenieś…") instead of removed "Tytuł i folder".
        note_btn = control(TITLE, "button")
        nb = note_btn.get_extents(Atspi.CoordType.SCREEN)
        sp.run(["xdotool", "mousemove", str(nb.x + nb.width // 2), str(nb.y + nb.height // 2), "click", "3"], check=True)
        click("Przenieś…", prefix=True)
        control("Folder docelowy", "combo box").grab_focus()
        key("End")
        key("Return")
        click("Przenieś", "button")
        until(lambda: scalar("SELECT f.name FROM notes n JOIN folders f ON n.folder_id=f.id WHERE n.title=?") == FOLDER, "Move failed")
        if find("Ukryj czat", "button"):
            click("Ukryj czat")
        screenshot("edytor.png")

        # Terminate only this test process, after SQLite confirmed the write.
        app.kill()
        app.wait(timeout=8)
        pause(.5)
        app = sp.Popen([binary], env=env)
        until(lambda: find("Biblioteka", "button"), "No window after restart")
        sp.run(["xdotool", "windowfocus", until(window, "No visible X11 window")], check=True)
        open_library()
        click("Szukaj — Ctrl+P", "button")
        focus("Szukaj w bibliotece")
        paste("pierwszych")
        click(TITLE, "button", prefix=True)
        control("Historia", "button")
        assert scalar(body) == SOURCE
        focus("Źródło LaTeX")
        key("ctrl+End")
        paste("\nDopisek zachowany przed przywróceniem.")
        until(lambda: scalar(body) == SOURCE + "\nDopisek zachowany przed przywróceniem.", "Autosave after restart")
        click("Historia")
        click("Generacja ", "toggle button", prefix=True)
        screenshot("historia.png")
        click("Przywróć wersję")
        click("Potwierdź przywrócenie")
        until(lambda: scalar(body) == SOURCE, "Restore failed")
        assert scalar(count) == 3
        click("Historia")
        focus("Źródło LaTeX")
        key("ctrl+End")
        paste("\nOstatnia zmiana.")
        assert scalar(body) == SOURCE, "Autosave ran before the close request"
        request_close(window())
        assert app.wait(timeout=10) == 0
        assert scalar(body) == SOURCE + "\nOstatnia zmiana."
        print("PASS native: autosave, Ctrl+S, File/Save, deduplication, move, SIGKILL/restart, search, restore, flush on close")
    except Exception:
        for accessible in Atspi.get_desktop(0):
            if accessible.get_name() == "mathnotes":
                print([(n.get_role_name(), n.get_name()) for n in descendants(accessible)], flush=True)
        raise
    finally:
        if app.poll() is None:
            app.terminate()
            app.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("images", type=Path)
    args = parser.parse_args()
    args.images.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="mathnotes-native-") as work:
        run(args.binary.resolve(), args.images.resolve(), Path(work))
