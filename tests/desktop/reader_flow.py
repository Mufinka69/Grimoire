"""Exercise the normal MathNotes PDF reader under Xvfb, GTK and AT-SPI."""
import argparse
import json
import os
from pathlib import Path
import socket
import sqlite3
import subprocess as sp
import tempfile

from editor_flow import Atspi, GLib, descendants, find as editor_find, focus, key, paste, pause, request_close, until


def find(name, role=None, prefix=False):
    try:
        return editor_find(name, role, prefix)
    except GLib.Error:
        # The GTK chooser and WebKit can retire accessible nodes mid-query.
        return None


def control(name, role=None, prefix=False):
    return until(lambda: find(name, role, prefix), f"Missing {role or 'control'}: {name}")


def click(name, role=None, prefix=False):
    assert control(name, role, prefix).do_action(0), f"Cannot activate {name}"
    pause(.12)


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


def visible_window():
    result = sp.run(["xdotool", "search", "--onlyvisible", "--name", "^mathnotes$"], capture_output=True, text=True)
    return result.stdout.strip().splitlines()[-1] if result.returncode == 0 else None


def screenshot(path):
    pause(.4)
    sp.run(["import", "-window", until(visible_window, "No window for screenshot"), str(path)], check=True)


def control_text(name):
    node = find(name, "entry") or find(name, "text")
    return Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node)) if node else None


def go_to(page):
    focus("Numer strony")
    key("ctrl+a")
    sp.run(["xdotool", "type", str(page)], check=True)
    key("Return")
    until(lambda: find(f"Strona {page}") and control_text("Numer strony") == str(page), f"Did not open page {page}")


def drag_fixture_text():
    # WebKitGTK need not expose fully transparent text runs over the canvas
    # through AT-SPI. Drag between the two runs of the known 300pt fixture.
    viewport = control("Strony dokumentu PDF").get_extents(Atspi.CoordType.SCREEN)
    width = min(820, viewport.width - 36)
    assert width > 0 and viewport.height > 0
    left = viewport.x + (viewport.width - width) / 2
    top = viewport.y + 10
    points = [round(left + 26 * width / 300), round(top + 92 * width / 300),
              round(left + 228 * width / 300), round(top + 126 * width / 300)]
    x0, y0, x1, y1 = map(str, points)
    sp.run(["xdotool", "mousemove", x0, y0, "mousedown", "1", "mousemove", x1, y1,
            "sleep", ".2", "mouseup", "1"], check=True)


def has_status(label):
    for application in Atspi.get_desktop(0):
        if application.get_name() != "mathnotes":
            continue
        for node in descendants(application):
            if node.get_role_name() == "status bar" and "Text" in node.get_interfaces():
                if label in (Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node)) or ""):
                    return True
    return False


def run(binary, fixtures, images, profile):
    assert os.getuid() != 0, "Run the release probe as an ordinary user"
    assert {name for _, name in socket.if_nameindex()} == {"lo"}, "Run in an offline network namespace"
    environment = dict(os.environ, XDG_DATA_HOME=str(profile), GTK_MODULES="gail:atk-bridge")
    database = profile / "com.mathnotes.app/profile/profile.sqlite3"

    def row(statement, title):
        with sqlite3.connect(f"file:{database}?mode=ro", uri=True) as db:
            return db.execute(statement, (title,)).fetchone()

    def position(title):
        return row("SELECT page, zoom, rotation FROM pdf_positions JOIN documents ON document_id=id WHERE title=?", title)

    def anchor(title):
        return row("SELECT page, quote, quads FROM pdf_anchors a JOIN pdf_anchor_groups g ON a.group_id=g.operation_id "
                   "JOIN documents d ON g.document_id=d.id WHERE d.title=?", title)

    def index_state(title):
        return row("SELECT status, completed_pages FROM pdf_index JOIN documents ON document_id=id WHERE title=?", title)

    def launch():
        process = sp.Popen([binary], env=environment)
        try:
            control("Importuj dokument", "button")
            sp.run(["xdotool", "windowfocus", until(visible_window, "Missing X11 window")], check=True)
        except Exception:
            process.terminate()
            process.wait(timeout=10)
            raise
        return process

    first, second, scan = "Geometria", "Duza ksiazka", "Skan"
    folder = "Analiza PDF"
    process = launch()
    try:
        click("Nowy folder", "button")
        focus("Nazwa folderu")
        paste(folder)
        click("Utwórz", "button")
        assert find("W górę", "button") is None, "ArrowUp button should be removed in v10.3.1"
        click("Wszystkie pliki", "button")
        choose_file("Importuj dokument", fixtures / f"{first}.pdf")
        control(first, "heading")
        control("Numer strony")
        pause(.7)
        drag_fixture_text()
        button = until(lambda: (node if (node := find("Zapisz zaznaczenie", "button")) and
                                node.get_state_set().contains(Atspi.StateType.SENSITIVE) else None), "Text selection did not enable saving")
        assert button.do_action(0)
        saved = until(lambda: anchor(first), "Anchor was not persisted")
        assert saved[0] == 1 and "całka wzorcowa" in saved[1] and "Drugi wiersz" in saved[1]
        assert len(json.loads(saved[2])) >= 2
        click("Powiększ", "button")
        click("Obróć o 90°", "button")
        until(lambda: position(first) == (1, 125, 90), "Zoom and rotation not persisted")
        assert find("Tytuł i folder", "button") is None, "Redundant Tytuł i folder form should be removed"
        pdf_btn = control(first, "button")
        pb = pdf_btn.get_extents(Atspi.CoordType.SCREEN)
        sp.run(["xdotool", "mousemove", str(pb.x + pb.width // 2), str(pb.y + pb.height // 2), "click", "3"], check=True)
        click("Przenieś…", prefix=True)
        control("Folder docelowy", "combo box").grab_focus()
        key("End")
        key("Return")
        click("Przenieś", "button")
        until(lambda: row("SELECT f.name FROM documents d JOIN folders f ON d.folder_id=f.id WHERE d.title=?", first) == (folder,),
              "Book not moved into folder")
        go_to(7)
        choose_file("Importuj dokument", fixtures / f"{second}.pdf")
        control(second, "heading")
        go_to(499)
        until(lambda: position(first) == (7, 125, 90) and position(second) == (499, 100, 0), "Position not independent per book")
        document = control("Strony dokumentu PDF")
        rendered = [node for node in descendants(document) if node.get_role_name() == "panel" and
                    (node.get_name() or "").startswith("Strona ")]
        assert 1 <= len(rendered) <= 5, "The large PDF has too many live page views"
        print(f"OK T18: dwa importy GTK, folder, strona 499 dużego PDF, osobne pozycje i skala, {len(rendered)} widoków stron", flush=True)

        process.kill()
        assert process.wait(timeout=10) < 0
        pause(.4)
        process = launch()
        click(second, "button", prefix=True)
        until(lambda: control_text("Numer strony") == "499", "Big book did not reopen at stored page")
        click("Szukaj", "button")
        click("Indeksuj tekst", "button")
        until(lambda: (state := index_state(second)) and state[0] == "running" and state[1] >= 4,
              "No index batch was persisted for the large book")
        click("Anuluj indeksowanie", "button")
        cancelled = until(lambda: state if (state := index_state(second)) and state[0] == "cancelled" else None,
                          "Indexing did not cancel")
        go_to(498)
        click("Wznów indeksowanie", "button")
        until(lambda: (state := index_state(second)) and state[1] > cancelled[1], "Resumed indexing did not advance")
        click("Anuluj indeksowanie", "button")
        until(lambda: (state := index_state(second)) and state[0] == "cancelled", "Resumed indexing did not stop")
        print("OK T21: wstrzymanie i wznowienie dużej książki oraz zmiana strony bez blokowania czytnika", flush=True)
        click(folder, "button")
        if not find(first, "button", prefix=True):
            click(f"Rozwiń {folder}", "button")
        click(first, "button", prefix=True)
        until(lambda: control_text("Numer strony") == "7", "Moved book did not reopen at stored page")
        go_to(1)
        click("Pomniejsz", "button")
        until(lambda: position(first) == (1, 100, 90), "Restored zoom or rotation is incorrect")
        assert anchor(first) == saved, "Anchor changed across restart or transform"
        for _ in range(3):
            click("Obróć o 90°", "button")
        until(lambda: position(first) == (1, 100, 0), "Page did not return to upright orientation")
        click("Pomniejsz", "button")
        click("Pomniejsz", "button")
        screenshot(images / "v7-reader.png")
        print("OK T19: prawdziwe dwuwierszowe zaznaczenie zachowane po obrocie i restarcie", flush=True)

        go_to(7)
        click("Szukaj", "button")
        click("Indeksuj tekst", "button")
        until(lambda: has_status("Indeks gotowy"), "Missing completed index status")
        focus("Szukaj w książce")
        paste("całka")
        key("Return")
        click("Strona 1", "button", prefix=True)
        until(lambda: control_text("Numer strony") == "1", "Search hit did not open its page")
        screenshot(images / "v7-index.png")
        click("Wszystkie pliki", "button")
        choose_file("Importuj dokument", fixtures / f"{scan}.pdf")
        control(scan, "heading")
        click("Szukaj", "button")
        click("Indeksuj tekst", "button")
        until(lambda: has_status("Skan bez warstwy tekstowej"), "Missing scan-only status")
        request_close(until(visible_window, "No window to close"))
        assert process.wait(timeout=10) == 0
        print("PASS native T18/T19/T21: relaunch, indeks, polska fraza, skok do wyniku, stan skanu", flush=True)
    except Exception:
        if visible_window():
            screenshot(images / "reader-failure.png")
        for app in Atspi.get_desktop(0):
            if app.get_name() == "mathnotes":
                print([(node.get_role_name(), node.get_name()) for node in descendants(app)], flush=True)
        raise
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("screenshots", type=Path)
    args = parser.parse_args()
    args.screenshots.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="mathnotes-reader-") as data:
        run(args.binary.resolve(), args.fixtures.resolve(), args.screenshots.resolve(), Path(data))
