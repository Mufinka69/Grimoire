"""Exercise the local Arch compile, native TeX export and OCR workspace."""
import argparse
import os
from pathlib import Path
import subprocess as sp
import tempfile

from editor_flow import Atspi, GLib, click, control, descendants, find, focus, key, paste, pause, request_close, until
from reader_flow import screenshot, visible_window


SOURCE = "Zażółć gęślą jaźń.\n\\[\\int_0^1 x^2\\,dx=\\frac13.\\]"
EDITED = "Skorygowany wzór.\n\\[x^2 + 1 = 2.\\]"
OCR_EDITED = "Ręczna korekta.\n\\[\\sqrt{4} = 2.\\]"


def set_source(source):
    sp.run(["xdotool", "mousemove", "800", "400", "click", "--repeat", "15", "4"], check=True)
    pause(.15)
    focus("Źródło LaTeX")
    key("ctrl+a")
    paste(source)


def wait_text(expected):
    def locate():
        try:
            if find(expected):
                return True
            for app in Atspi.get_desktop(0):
                if app.get_name() != "mathnotes":
                    continue
                for node in descendants(app):
                    if "Text" in node.get_interfaces():
                        if expected in (Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node)) or ""):
                            return True
        except GLib.Error:
            # A native dialog can disappear between collecting and querying its nodes.
            return False
        return False
    until(locate, f"Missing text: {expected}")


def compile_note():
    def enabled():
        button = find("Kompiluj LaTeX", "button")
        return button if button and button.get_state_set().contains(Atspi.StateType.SENSITIVE) else None
    assert until(enabled, "Compile button was not enabled").do_action(0)


def choose_export(path, action):
    def filename_entry():
        dialog = find("Eksportuj do LaTeX", prefix=True)
        if not dialog:
            return None
        for node in descendants(dialog):
            if "EditableText" not in node.get_interfaces():
                continue
            value = Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node)) or ""
            if value.endswith(".tex"):
                return node
        return None
    entry = until(filename_entry, "GTK save dialog has no suggested filename")
    assert Atspi.EditableText.set_text_contents(entry, str(path))
    assert Atspi.Text.get_text(entry, 0, Atspi.Text.get_character_count(entry)) == str(path)
    if action == "cancel-picker":
        click("Anuluj", "button")
    else:
        click("Zapisz", "button")
    if action in ("Anuluj", "Zastąp plik"):
        wait_text("Zastąpić istniejący plik?")
        click(action, "button")


def check_export(out):
    set_source(SOURCE)
    click("Plik")
    click("Eksportuj do .tex", "button")
    choose_export(out, "cancel-picker")
    assert not out.exists()
    click("Plik")
    click("Eksportuj do .tex", "button")
    choose_export(out.with_suffix(""), None)
    wait_text("Zapisano plik .tex.")
    first = out.read_text()
    assert first.startswith("\\documentclass{article}\n") and f"{SOURCE}\n\\end{{document}}" in first
    set_source(EDITED)
    for action in ("Anuluj", "Zastąp plik"):
        click("Plik")
        click("Eksportuj do .tex", "button")
        choose_export(out.with_suffix(""), action)
        if action == "Anuluj":
            assert out.read_text() == first
        else:
            wait_text("Zapisano plik .tex.")
            until(lambda: f"{EDITED}\n\\end{{document}}" in out.read_text(), "Export did not replace file")
    assert not out.with_suffix("").exists()
    assert not list(out.parent.glob(".mathnotes-recovery-*.tex"))
    print("OK eksport: anulowanie GTK, uzupełnienie .tex, samodzielny UTF-8 LaTeX, odmowa i jawne potwierdzenie nadpisania", flush=True)


def check_ocr_export(out, images):
    click("Zdjęcie notatki", "button")
    click("Wczytaj próbkę", "button")
    click("Pokaż transkrypcję testową", "button")
    wait_text("Wczytano deterministyczną transkrypcję testową.")
    screenshot(images / "v7-ocr.png")
    focus("Roboczy LaTeX")
    key("ctrl+a")
    paste(OCR_EDITED)
    click("Eksportuj .tex", "button")
    choose_export(out, None)
    wait_text("Zapisano plik .tex.")
    exported = out.read_text(encoding="utf-8")
    assert exported.startswith("\\documentclass{article}\n")
    assert f"{OCR_EDITED}\n\\end{{document}}" in exported
    click("Zamknij okno transkrypcji", "button")
    print("OK OCR: deterministyczna próbka, ręczna korekta i zapis UTF-8 przez selektor GTK", flush=True)


def run(binary, images, profile, export_only):
    assert os.getuid() != 0, "Use an ordinary user for the desktop test"
    config = profile / "chooser-config"
    config.mkdir()
    (config / "user-dirs.dirs").write_text(f'XDG_DOCUMENTS_DIR="{profile}"\n')
    environment = {**os.environ, "XDG_DATA_HOME": str(profile), "XDG_CONFIG_HOME": str(config),
                   "GTK_MODULES": "gail:atk-bridge"}
    process = sp.Popen([binary], env=environment, cwd=profile)
    out = profile / "Dowód.tex"
    try:
        control("Nowa notatka", "button")
        sp.run(["xdotool", "windowfocus", until(visible_window, "Missing X11 window")], check=True)
        click("Nowa notatka", "button")
        focus("Tytuł nowej notatki")
        paste("Całka i wielomian")
        click("Utwórz", "button")
        if export_only:
            check_export(out)
            check_ocr_export(profile / "Dowód OCR.tex", images)
            request_close(until(visible_window, "No window to close"))
            assert process.wait(timeout=10) == 0
            return

        set_source(SOURCE)
        compile_note()
        wait_text("Skład zakończony.")
        control("Strona 1 wyniku składu", "image")
        # Bring the start of the PDF into the capture without shrinking the app.
        sp.run(["xdotool", "mousemove", "800", "650", "click", "--repeat", "7", "5"], check=True)
        screenshot(images / "v7-latex.png")

        set_source(r"\nieznanemakroMathNotes")
        wait_text("PDF pochodzi ze starszej wersji notatki.")
        compile_note()
        wait_text("LaTeX nie utworzył dokumentu PDF.")
        click("Przejdź do wiersza 1", "button")
        set_source(r"\loop\iftrue\repeat")
        compile_note()
        wait_text("Skład LaTeX w izolacji…")
        click("Anuluj skład", "button")
        wait_text("Anulowano skład.")
        print("OK T14/T15: izolowany skład, PDF.js, starsza generacja, błąd z przejściem do źródła i anulowanie", flush=True)

        check_export(out)
        check_ocr_export(profile / "Dowód OCR.tex", images)
        request_close(until(visible_window, "No window to close"))
        assert process.wait(timeout=10) == 0
        print("PASS native LaTeX, export and OCR fixture", flush=True)
    except Exception:
        for app in Atspi.get_desktop(0):
            if app.get_name() == "mathnotes":
                print([(node.get_role_name(), node.get_name()) for node in descendants(app)], flush=True)
        if visible_window():
            screenshot(images / "tex-failure.png")
        raise
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("screenshots", type=Path)
    parser.add_argument("--export-only", action="store_true")
    args = parser.parse_args()
    args.screenshots.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="mathnotes-tex-ui-") as data:
        run(args.binary.resolve(), args.screenshots.resolve(), Path(data), args.export_only)
