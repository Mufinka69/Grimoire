"""Run under isolated Xvfb/D-Bus with the synthetic PDF fixtures from pdf-generate.mjs --reader."""
import argparse
import base64
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import tempfile

from editor_flow import Atspi, SOURCE, descendants, focus, key, paste, pause, request_close, until
from reader_flow import choose_file, click, control, find, screenshot, visible_window
from v10_2_gui_flow import import_image_via_gtk
from live_ocr_flow import wait_text

WEBP = "UklGRjoAAABXRUJQVlA4IC4AAADQAQCdASoQAAwAAUAmJaACdLoB+AADsAD+82mX/mwIGaH0wf+mkeNI8aR8poAA"


def point(name):
    bounds = control(name, "button").get_extents(Atspi.CoordType.SCREEN)
    assert bounds.width > 0 and bounds.height > 0
    return str(bounds.x + bounds.width // 2), str(bounds.y + bounds.height // 2)


def menu(name):
    sp.run(["xdotool", "mousemove", *point(name), "click", "3"], check=True)
    control("Przenieś…", prefix=True)


def create(name, folder=True):
    click("Nowy folder" if folder else "Nowa notatka", "button")
    focus("Nazwa folderu" if folder else "Tytuł nowej notatki")
    paste(name)
    click("Utwórz", "button")
    control(name, "button")


def run(binary, fixtures, images, profile):
    env = dict(os.environ, XDG_DATA_HOME=str(profile), XDG_CONFIG_HOME=str(profile), GTK_MODULES="gail:atk-bridge")
    database = profile / "com.mathnotes.app/profile/profile.sqlite3"

    def read(sql):
        with sqlite3.connect(f"file:{database}?mode=ro", uri=True) as db:
            return db.execute(sql).fetchone()[0]

    def start():
        process = sp.Popen([binary], env=env)
        control("Nowy folder", "button")
        sp.run(["xdotool", "windowfocus", until(visible_window, "Missing X11 window")], check=True)
        return process

    process = start()
    try:
        create("Algebra liniowa")
        create("Podręczniki")
        choose_file("Importuj dokument", fixtures / "Geometria.pdf")
        control("Geometria", "heading")
        control("Numer strony")
        click("Wszystkie pliki", "button")
        create("Analiza")
        create("Szeregi")
        create("Szereg geometryczny", False)
        focus("Źródło LaTeX")
        paste(SOURCE)
        key("ctrl+s")
        until(lambda: read("SELECT count(*) FROM note_revisions") == 1, "Missing revision")
        menu("Szereg geometryczny")
        click("Dodaj do ulubionych", prefix=True)
        menu("Analiza")
        click("Zmień nazwę", prefix=True)
        control("Nowa nazwa", "entry")
        key("ctrl+a")
        paste("Analiza matematyczna")
        key("Return")
        control("Analiza matematyczna", "button")
        x, y = point("Granice ciągów")
        sp.run(["xdotool", "mousemove", x, y, "mousedown", "1", "sleep", ".2",
                "mousemove", str(int(x)+20), str(int(y)-10), "sleep", ".3",
                "mousemove", *point("Analiza matematyczna"), "sleep", ".4", "mouseup", "1"], check=True)
        until(lambda: read("SELECT count(*) FROM notes WHERE folder_id IS NOT NULL") == 2, "Native drag failed")
        # A real pointer click on the folder row collapses and selects it.
        sp.run(["xdotool", "mousemove", *point("Analiza matematyczna"), "click", "1"], check=True)
        until(lambda: find("Szeregi", "button") is None, "Folder click did not collapse")
        control("Przejdź do folderu Analiza matematyczna", "button")
        # WebKitGTK exposes aria-haspopup=menu as a combo box in AT-SPI.
        options = control("Opcje Analiza matematyczna")
        bounds = options.get_extents(Atspi.CoordType.SCREEN)
        sp.run(["xdotool", "mousemove", str(bounds.x + bounds.width // 2),
                str(bounds.y + bounds.height // 2), "click", "1"], check=True)
        control("Przenieś…", prefix=True)
        key("Escape")
        assert find("Szeregi", "button") is None
        menu("Analiza matematyczna")
        key("Escape")
        assert find("Szeregi", "button") is None
        size = control("Szerokość biblioteki", "separator")
        size.grab_focus()
        pause(.2)
        key("shift+Right")
        key("Right")
        pause(.3)
        request_close(visible_window())
        assert process.wait(timeout=10) == 0
        pause(.6)
        process = start()
        assert control("Szerokość biblioteki", "separator").get_extents(Atspi.CoordType.SCREEN).x == 328
        control("Geometria", "button")
        assert find("Szeregi", "button") is None, "Collapsed folder must survive relaunch"
        sp.run(["xdotool", "mousemove", *point("Analiza matematyczna"), "click", "1"], check=True)
        control("Szeregi", "button")
        click("Szereg geometryczny", "button")
        control("Historia", "button")
        assert read("SELECT latex FROM note_working_copies JOIN notes ON note_id=id WHERE title='Szereg geometryczny'") == SOURCE
        sp.run(["xdotool", "mousemove", "900", "115", "click", "1"], check=True)
        assert find("W górę", "button") is None, "ArrowUp button must be removed"
        assert find("Tytuł i folder", "button") is None, "Tytuł i folder form must be removed"
        # Verify compact header (search hidden by default, single row icons), breadcrumbs, and top-left toggle.
        assert find("Szukaj w bibliotece", "entry") is None, "Search box must be hidden by default in v10.3.2"
        search_btn = control("Szukaj — Ctrl+P", "button")
        note_btn = control("Nowa notatka", "button")
        folder_btn = control("Nowy folder", "button")
        import_btn = control("Importuj dokument", "button")
        assert abs(search_btn.get_extents(Atspi.CoordType.SCREEN).y - import_btn.get_extents(Atspi.CoordType.SCREEN).y) <= 4
        assert note_btn.get_extents(Atspi.CoordType.SCREEN).width == folder_btn.get_extents(Atspi.CoordType.SCREEN).width
        control("Przejdź do: Biblioteka", "button")
        control("Przejdź do folderu Analiza matematyczna", "button")
        control("Przejdź do folderu Szeregi", "button")
        toggle = control("Biblioteka", "button")
        open_box = toggle.get_extents(Atspi.CoordType.SCREEN)
        assert open_box.x < 60 and open_box.y < 80, f"Sidebar toggle not in top-left corner: {open_box}"
        screenshot(images / "biblioteka.png")
        # Open collapsible search via icon, verify search works, capture screenshot, close with Escape.
        search_btn.do_action(0)
        focus("Szukaj w bibliotece")
        paste("Szereg")
        pause(.35)
        screenshot(images / "biblioteka-szukaj.png")
        key("Escape")
        until(lambda: find("Szukaj w bibliotece", "entry") is None, "Search did not close on Escape")
        # Navigate via breadcrumb click to Analiza matematyczna, then back to Szeregi.
        click("Przejdź do folderu Analiza matematyczna", "button")
        until(lambda: find("Przejdź do folderu Szeregi", "button") is None, "Breadcrumb did not navigate up")
        click("Szeregi", "button")
        control("Przejdź do folderu Szeregi", "button")
        # Collapse library via top-left button and verify identical toggle position & no shift.
        toggle.do_action(0)
        pause(.25)
        closed_box = control("Biblioteka", "button").get_extents(Atspi.CoordType.SCREEN)
        assert (closed_box.x, closed_box.y, closed_box.width, closed_box.height) == (
            open_box.x, open_box.y, open_box.width, open_box.height
        ), f"Toggle moved when collapsing: {open_box} -> {closed_box}"
        screenshot(images / "biblioteka-zwinieta.png")
        control("Biblioteka", "button").do_action(0)
        pause(.25)
        # Verify Plik menu auto-closes on outside click and Escape.
        click("Plik")
        control("Eksportuj do .tex", "button")
        sp.run(["xdotool", "mousemove", "900", "220", "click", "1"], check=True)
        until(lambda: find("Eksportuj do .tex", "button") is None, "Plik menu did not close on outside click")
        click("Plik")
        control("Eksportuj do .tex", "button")
        key("Escape")
        until(lambda: find("Eksportuj do .tex", "button") is None, "Plik menu did not close on Escape")
        window = visible_window()
        menu("Geometria")
        pause(.25)
        sp.run(["import", "-window", window, str(images / "menu.png")], check=True)
        click("Zmień nazwę", prefix=True)
        control("Nowa nazwa", "entry")
        key("ctrl+a")
        paste("Geometria afiniczna")
        key("Return")
        control("Geometria afiniczna", "button")
        menu("Geometria afiniczna")
        click("Przenieś…", prefix=True)
        control("Folder docelowy", "combo box").grab_focus()
        key("Home")
        key("Return")
        click("Przenieś", "button")
        until(lambda: read("SELECT count(*) FROM documents WHERE folder_id IS NULL") == 1, "Move PDF failed")
        menu("Geometria afiniczna")
        click("Usuń", prefix=True)
        click("Przenieś do kosza", "button")
        until(lambda: read("SELECT trashed FROM documents") == 1, "Trash PDF failed")
        click("Kosz", "button")
        click("Przywróć", "button", prefix=True)
        until(lambda: read("SELECT trashed FROM documents") == 0, "Restore PDF failed")
        click("Zamknij", "button")
        click("Geometria afiniczna", "button")
        control("Numer strony")
        click("Zdjęcie notatki", "button")
        image = profile / "synthetic-webp.jpg"
        image.write_bytes(base64.b64decode(WEBP))
        import_image_via_gtk(image)
        wait_text("Wczytano i przygotowano zdjęcie bez metadanych.", timeout=15)
        assert find("Powrót", "button") is None, "Legacy Powrót button must be removed"
        control("Anuluj", "button")
        click("Zamknij okno transkrypcji", "button")
        request_close(visible_window())
        assert process.wait(timeout=10) == 0
        print("PASS native library, breadcrumbs, toggle invariance, Plik auto-close, PDF, rename, favorite, drag, relaunch, source, WebP.jpg, OCR X close")
    except Exception:
        if visible_window():
            screenshot(images / "library-failure.png")
        for app in Atspi.get_desktop(0):
            if app.get_name() == "mathnotes":
                print([(node.get_role_name(), node.get_name()) for node in descendants(app)])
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
    with tempfile.TemporaryDirectory(prefix="mathnotes-library-") as data:
        run(args.binary.resolve(), args.fixtures.resolve(), args.screenshots.resolve(), Path(data))
