"""Verify the full real local Ollama OCR flow in the native Tauri GUI (WebKitGTK + AT-SPI).

Exercises:
1. Opening the native OCR workspace from the main MathNotes window.
2. Loading a synthetic PNG sample (R13 native preparation).
3. Verifying the isolated Ollama HMAC bridge badge & running live model discovery.
4. Selecting `qwen3-vl:8b-instruct`, preparing an immutable OCR manifest, checking
   explicit manual approval, and running live local OCR inference.
5. Verifying live processing status, duration, real LaTeX output, rendered KaTeX
   preview, manual Polish edit preservation, cancellation flow, and native GTK `.tex` export.
"""

import argparse
import os
from pathlib import Path
import subprocess as sp
import tempfile
import time

from editor_flow import Atspi, GLib, click, control, descendants, find, focus, key, paste, pause, request_close, until
from reader_flow import screenshot, visible_window
from tex_flow import choose_export


def wait_text(expected: str, timeout: float = 45.0):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            if find(expected):
                return True
            for app in Atspi.get_desktop(0):
                if app.get_name() != "mathnotes":
                    continue
                for node in descendants(app):
                    name = node.get_name() or ""
                    if expected in name:
                        return True
                    if "Text" in node.get_interfaces():
                        txt = Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node)) or ""
                        if expected in txt:
                            return True
        except GLib.Error:
            pass
        pause(0.1)
    raise AssertionError(f"Timeout ({timeout}s) waiting for text: {expected}")


def get_textarea_value(label: str) -> str:
    node = until(lambda: find(label, "entry") or find(label, "text"), f"Missing textarea: {label}")
    return Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node)) or ""


def find_checkbox_with_text(substr: str):
    for app in Atspi.get_desktop(0):
        if app.get_name() != "mathnotes":
            continue
        for node in descendants(app):
            if node.get_role_name() == "check box":
                name = node.get_name() or ""
                if substr in name or not substr:
                    return node
    return None


def click_checkbox(substr: str):
    box = until(lambda: find_checkbox_with_text(substr), f"Missing checkbox matching: {substr}")
    if not box.do_action(0):
        bounds = box.get_extents(Atspi.CoordType.SCREEN)
        sp.run(
            ["xdotool", "mousemove", str(bounds.x + max(4, bounds.width // 2)),
             str(bounds.y + max(4, bounds.height // 2)), "click", "1"],
            check=True,
        )
    pause(0.15)


def run(binary: Path, screenshots: Path, profile: Path, ollama_url: str, token_file: str):
    assert os.getuid() != 0, "Use an ordinary user for the desktop test"
    config = profile / "chooser-config"
    config.mkdir()
    (config / "user-dirs.dirs").write_text(f'XDG_DOCUMENTS_DIR="{profile}"\n', encoding="utf-8")

    env = {
        **os.environ,
        "XDG_DATA_HOME": str(profile),
        "XDG_CONFIG_HOME": str(config),
        "GTK_MODULES": "gail:atk-bridge",
        "MATHNOTES_OLLAMA_URL": ollama_url,
        "MATHNOTES_OLLAMA_TOKEN_FILE": token_file,
        "MATHNOTES_OLLAMA_REQUIRE_ISOLATED": "1",
    }
    process = sp.Popen([str(binary)], env=env, cwd=profile)
    out_tex = profile / "OcrLiveNative.tex"
    try:
        control("Zdjęcie notatki", "button")
        win = until(visible_window, "Missing X11 window")
        sp.run(["xdotool", "windowfocus", win], check=True)
        pause(0.2)

        # 1. Open OCR workspace and verify configured isolated bridge badge.
        click("Zdjęcie notatki", "button")
        wait_text("Skonfigurowano izolowany mostek Ollama", timeout=15)
        print("OK GUI: otwarto widok OCR i potwierdzono konfigurację izolowanego mostka", flush=True)

        # 2. Load synthetic sample PNG (pl-03.png via 'Wczytaj próbkę').
        click("Wczytaj próbkę", "button")
        wait_text("Wczytano i przygotowano zdjęcie bez metadanych.", timeout=15)
        print("OK GUI: wczytano i przygotowano próbkę syntetyczną natywnie (R13)", flush=True)

        # 3. Discover live isolated Ollama models -> HMAC verified + auto-selects qwen3-vl:8b-instruct.
        click("Wykryj lokalne modele Ollama", "button")
        wait_text("Zweryfikowany izolowany mostek Ollama", timeout=15)
        wait_text("qwen3-vl:8b-instruct", timeout=15)
        print("OK GUI: wykryto modele Ollama przez zweryfikowany mostek HMAC (qwen3-vl:8b-instruct)", flush=True)

        # 4. Prepare immutable OCR manifest.
        click("Przygotuj manifest OCR", "button")
        wait_text("Zatwierdź ręcznie przed inferencją.", timeout=15)
        print("OK GUI: przygotowano niezmienny manifest OCR", flush=True)

        # 5. Explicitly approve the manifest and run real local Ollama OCR!
        click_checkbox("Jawnie zatwierdzam manifest")
        click("Uruchom lokalny OCR (Ollama)", "button")

        # Wait for live inference result (should be ~3-15s on qwen3-vl:8b-instruct).
        wait_text("Zakończono lokalne rozpoznawanie OCR", timeout=90)
        wait_text("Czas operacji:", timeout=10)
        latex_text = get_textarea_value("Roboczy LaTeX")
        assert len(latex_text.strip()) > 10, f"Empty OCR output in GUI: {latex_text!r}"
        assert "dowodzie" in latex_text.lower() or "a_{2}" in latex_text or "a_2" in latex_text, (
            f"Unexpected live OCR content for pl-03: {latex_text!r}"
        )
        print(f"OK GUI: rzeczywisty lokalny OCR zakończony ({len(latex_text)} znaków LaTeX)", flush=True)
        print(f"--- GUI LATEX ---\n{latex_text}\n-----------------", flush=True)

        # Verify live KaTeX preview button/panel is rendered.
        wait_text("Ukryj podgląd LaTeX", timeout=10)
        screenshot(screenshots / "v10_1-live-ocr-gui.png")

        # 6. Manual Polish edit preservation check + native GTK .tex export.
        manual_suffix = "\n% Ręczna korekta w natywnym GUI Tauri: żółć."
        edited_full = latex_text + manual_suffix
        focus("Roboczy LaTeX")
        key("ctrl+a")
        paste(edited_full)
        wait_text("Ręczna korekta", timeout=10)
        assert "Ręczna korekta w natywnym GUI Tauri: żółć." in get_textarea_value("Roboczy LaTeX")
        print("OK GUI: ręczna korekta zachowana i oznaczona", flush=True)

        click("Eksportuj .tex", "button")
        choose_export(out_tex, None)
        wait_text("Zapisano plik .tex.", timeout=15)
        exported = out_tex.read_text(encoding="utf-8")
        assert exported.startswith("\\documentclass{article}\n")
        assert "Ręczna korekta w natywnym GUI Tauri: żółć." in exported
        print(f"OK GUI: wyeksportowano .tex ({len(exported)} B) z rzeczywistego OCR + ręcznej korekty", flush=True)

        # 7. Verify cancel button works during an active live OCR run without losing manual edits.
        # Add an extra unsaved manual edit before triggering a second run & cancelling it.
        extra_edit = edited_full + "\n% Zachowaj tę zmianę przy anulowaniu."
        focus("Roboczy LaTeX")
        key("ctrl+a")
        paste(extra_edit)
        click("Przygotuj manifest OCR", "button")
        wait_text("Zatwierdź ręcznie przed inferencją.", timeout=15)
        click_checkbox("Jawnie zatwierdzam manifest")
        click("Uruchom lokalny OCR (Ollama)", "button")
        # Immediately click cancel while processing
        cancel_btn = until(lambda: find("Anuluj operację", "button"), "Missing cancel button during OCR")
        assert cancel_btn.do_action(0)
        wait_text("Anulowano.", timeout=30)
        after_cancel = get_textarea_value("Roboczy LaTeX")
        assert "Zachowaj tę zmianę przy anulowaniu." in after_cancel, (
            f"Manual edit lost after cancel! got: {after_cancel!r}"
        )
        print("OK GUI: anulowanie operacji OCR działa i zachowuje ręczne poprawki", flush=True)

        # Close cleanly (confirm discarding unsaved extra edit if prompted).
        request_close(until(visible_window, "No window to close"))
        pause(0.5)
        if process.poll() is None:
            # Handle confirmation dialog if shown or terminate cleanly
            ok_btn = find("OK", "button") or find("Tak", "button")
            if ok_btn:
                ok_btn.do_action(0)
        try:
            process.wait(timeout=10)
        except sp.TimeoutExpired:
            process.terminate()
            process.wait(timeout=5)
        print("PASS NATIVE TAURI GUI LIVE ISOLATED OLLAMA OCR FLOW", flush=True)
    except Exception:
        try:
            for app in Atspi.get_desktop(0):
                if app.get_name() == "mathnotes":
                    print([(node.get_role_name(), node.get_name()) for node in descendants(app)], flush=True)
            if visible_window():
                screenshot(screenshots / "live-ocr-failure.png")
        except Exception:
            pass
        raise
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=10)
            except sp.TimeoutExpired:
                process.kill()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("screenshots", type=Path)
    parser.add_argument("--ollama-url", required=True)
    parser.add_argument("--token-file", required=True)
    args = parser.parse_args()
    args.screenshots.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="mathnotes-live-ocr-ui-") as data:
        run(args.binary.resolve(), args.screenshots.resolve(), Path(data), args.ollama_url, args.token_file)
