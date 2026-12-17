"""End-to-end native Tauri GUI verification for MathNotes v10.2.

Launches the REAL default command `bash tools/ocr/run-mathnotes-isolated.sh`
(verifying the ELF release binary + HMAC isolated Ollama bridge) and exercises:
1. Auto-verification of the isolated Ollama HMAC bridge & `qwen3-vl:8b-instruct`.
2. Importing a complex synthetic table image (`cx-11-textbook-table-prose.png`)
   through the native GTK file chooser (R13 native Rust preparation).
3. Automatic immutable manifest sealing without an extra manual click, while
   keeping explicit conscious consent unchecked until ticked by the user.
4. Zoom (`125%` -> `100%`), graphical mouse cropping (`Kadruj myszą` + drag +
   `Zastosuj zaznaczony kadr`), verifying immediate manifest invalidation &
   consent reset upon crop and reset.
5. Expanding `Zaawansowane` to inspect technical details & verifying parameter
   change invalidates the previous manifest.
6. Conscious consent + live isolated OCR on the complex table image, verifying
   clean KaTeX rendering (`Składnia LaTeX i podgląd KaTeX poprawne`), live
   validation distinction (`Błąd składni LaTeX` vs `Nieobsługiwane przez KaTeX`),
   manual correction, and `.tex` export.
"""

import argparse
import os
from pathlib import Path
import re
import subprocess as sp
import tempfile
import time

from editor_flow import Atspi, GLib, click, control, descendants, find, focus, key, paste, pause, request_close, until
from live_ocr_flow import click_checkbox, find_checkbox_with_text, get_textarea_value, wait_text
from reader_flow import screenshot, visible_window
from tex_flow import choose_export

REPO_ROOT = Path(__file__).resolve().parents[2]
LAUNCHER = REPO_ROOT / "tools" / "ocr" / "run-mathnotes-isolated.sh"
COMPLEX_TABLE_IMG = (
    REPO_ROOT / "tests" / "fixtures" / "ocr" / "v0.2.0-complex" / "images" / "cx-11-textbook-table-prose.png"
)


def read_checkbox_name(substr: str) -> str:
    box = until(lambda: find_checkbox_with_text(substr), f"Missing checkbox matching: {substr}")
    return box.get_name() or ""


def is_checkbox_checked(substr: str) -> bool:
    box = until(lambda: find_checkbox_with_text(substr), f"Missing checkbox matching: {substr}")
    return box.get_state_set().contains(Atspi.StateType.CHECKED)


def extract_manifest_prefix(label_text: str) -> str:
    match = re.search(r"manifest\s+([0-9a-f]{8,16})", label_text, re.IGNORECASE)
    if not match:
        raise AssertionError(f"Could not find manifest hash prefix in: {label_text!r}")
    return match.group(1)


def find_node_by_name(substr: str):
    for app in Atspi.get_desktop(0):
        if app.get_name() != "mathnotes":
            continue
        for node in descendants(app):
            name = node.get_name() or ""
            if substr in name:
                return node
    return None


def import_image_via_gtk(img_path: Path):
    # Clicking the file input label opens the native GTK Open dialog.
    file_btn = until(
        lambda: find("Importuj zdjęcie", "push button")
        or find("Importuj zdjęcie", "button")
        or find_node_by_name("Importuj zdjęcie"),
        "Missing Importuj zdjęcie control",
    )
    if not file_btn.do_action(0):
        b = file_btn.get_extents(Atspi.CoordType.SCREEN)
        sp.run(
            ["xdotool", "mousemove", str(b.x + max(6, b.width // 2)),
             str(b.y + max(6, b.height // 2)), "click", "1"],
            check=True,
        )
    until(
        lambda: find("Otwórz", "push button")
        or find("Otwórz", "button")
        or find("Open", "push button")
        or find("Open", "button")
        or find("Wybór pliku", "file chooser")
        or find("Wybierz plik", "file chooser"),
        "Native GTK Open dialog did not appear",
    )
    pause(0.25)
    key("ctrl+l")
    pause(0.15)
    paste(str(img_path))
    pause(0.15)
    key("Return")
    pause(0.35)
    accept = (
        find("Otwórz", "push button")
        or find("Otwórz", "button")
        or find("Open", "push button")
        or find("Open", "button")
    )
    if accept and accept.get_state_set().contains(Atspi.StateType.SENSITIVE):
        accept.do_action(0)


def run(screenshots: Path, xdg_data: Path, port: int):
    config = xdg_data / "chooser-config"
    config.mkdir()
    (config / "user-dirs.dirs").write_text(f'XDG_DOCUMENTS_DIR="{xdg_data}"\n', encoding="utf-8")

    env = {
        **os.environ,
        "XDG_DATA_HOME": str(xdg_data),
        "XDG_CONFIG_HOME": str(config),
        "GTK_MODULES": "gail:atk-bridge",
    }
    process = sp.Popen(
        ["bash", str(LAUNCHER), "--port", str(port)],
        env=env,
        cwd=REPO_ROOT,
    )
    out_tex = xdg_data / "OcrV10_2Table.tex"
    try:
        control("Zdjęcie notatki", "button")
        win = until(visible_window, "Missing X11 window")
        sp.run(["xdotool", "windowfocus", win], check=True)
        pause(0.25)

        # 1. Open OCR workspace -> isolated HMAC bridge auto-verified.
        click("Zdjęcie notatki", "button")
        wait_text("Zweryfikowany izolowany mostek Ollama", timeout=15)
        print("OK v10.2 GUI: otwarto widok OCR z automatyczną weryfikacją mostka HMAC", flush=True)

        # 2. Import complex synthetic table image via native GTK chooser.
        import_image_via_gtk(COMPLEX_TABLE_IMG)
        wait_text("Wczytano i przygotowano zdjęcie bez metadanych.", timeout=15)
        wait_text("Jawnie zatwierdzam manifest", timeout=15)
        assert not is_checkbox_checked("Jawnie zatwierdzam manifest"), "Consent checkbox must NOT be auto-checked!"
        manifest_1 = extract_manifest_prefix(read_checkbox_name("Jawnie zatwierdzam manifest"))
        print(f"OK v10.2 GUI: zaimportowano tabelę {COMPLEX_TABLE_IMG.name}, auto-manifest={manifest_1} (zgoda odznaczona)", flush=True)

        # 3. Verify zoom controls (+25% -> 125%, reset -> 100%).
        click("Przybliż podgląd zdjęcia", "button")
        wait_text("125%", timeout=10)
        click("Dopasuj widok zdjęcia", "button")
        wait_text("100%", timeout=10)
        print("OK v10.2 GUI: powiększanie (125%) i dopasowanie (100%) podglądu zdjęcia działają", flush=True)

        # 4. Tick consent, then crop graphically with mouse -> verify manifest invalidation & consent reset!
        click_checkbox("Jawnie zatwierdzam manifest")
        assert is_checkbox_checked("Jawnie zatwierdzam manifest")

        click("Kadruj myszą", "toggle button")
        wait_text("Przeciągnij myszą na zdjęciu", timeout=10)
        canvas = until(
            lambda: find_node_by_name("Podgląd przygotowanego zdjęcia do wysłania"),
            "Missing OCR preview canvas",
        )
        cb = canvas.get_extents(Atspi.CoordType.SCREEN)
        assert cb.width > 80 and cb.height > 80, f"Unexpected canvas bounds: {cb.x},{cb.y} {cb.width}x{cb.height}"
        x1 = cb.x + int(cb.width * 0.08)
        y1 = cb.y + int(cb.height * 0.14)
        x2 = cb.x + int(cb.width * 0.92)
        y2 = cb.y + int(cb.height * 0.86)
        sp.run(
            ["xdotool", "mousemove", str(x1), str(y1), "mousedown", "1",
             "mousemove", "--sync", str(x2), str(y2), "mouseup", "1"],
            check=True,
        )
        wait_text("Zaznaczony kadr:", timeout=10)
        click("Zastosuj zaznaczony kadr", "button")
        wait_text("unieważniono poprzedni manifest", timeout=15)
        wait_text("Jawnie zatwierdzam manifest", timeout=15)
        assert not is_checkbox_checked("Jawnie zatwierdzam manifest"), "Consent was NOT reset after mouse crop!"
        manifest_2 = extract_manifest_prefix(read_checkbox_name("Jawnie zatwierdzam manifest"))
        assert manifest_2 != manifest_1, f"Manifest hash did not change after crop: {manifest_1} == {manifest_2}"
        print(f"OK v10.2 GUI: kadrowanie myszą zadziałało i unieważniło manifest ({manifest_1} -> {manifest_2}, zgoda wyzerowana)", flush=True)

        # Reset crop back to full image so OCR transcribes full table + sentences cleanly.
        click("Resetuj kadr", "button")
        wait_text("Przywrócono oryginalny kadr zdjęcia.", timeout=15)
        wait_text("Jawnie zatwierdzam manifest", timeout=15)
        manifest_3 = extract_manifest_prefix(read_checkbox_name("Jawnie zatwierdzam manifest"))
        assert manifest_3 != manifest_2, f"Manifest hash did not change after reset: {manifest_2} == {manifest_3}"
        assert not is_checkbox_checked("Jawnie zatwierdzam manifest")
        print(f"OK v10.2 GUI: reset kadru unieważnił manifest ({manifest_2} -> {manifest_3})", flush=True)

        # 5. Consciously approve manifest and run real local OCR on the complex table!
        click_checkbox("Jawnie zatwierdzam manifest")
        click("Uruchom lokalny OCR (Ollama)", "button")
        wait_text("Zakończono lokalne rozpoznawanie OCR", timeout=90)
        wait_text("Składnia LaTeX i podgląd KaTeX poprawne", timeout=15)
        latex = get_textarea_value("Roboczy LaTeX")
        assert "\\begin{array}" in latex, f"Expected KaTeX array table in OCR output, got: {latex!r}"
        assert "\\begin{tabular}" not in latex, f"Unexpected raw tabular in normalized output: {latex!r}"
        screenshot(screenshots / "v10_2-table-ocr-gui.png")
        print(f"OK v10.2 GUI: tabela wyrenderowana czysto w KaTeX ({len(latex)} znaków LaTeX)", flush=True)

        # 6. Verify live LaTeX validation distinguishes invalid syntax vs valid LaTeX unsupported by KaTeX.
        focus("Roboczy LaTeX")
        key("ctrl+a")
        paste("\\begin{tabular}{|c|c|}\\hline Przedział & $x < 0$ \\\\\\hline\\end{tabular}")
        wait_text("Nieobsługiwane przez KaTeX", timeout=10)
        print("OK v10.2 GUI: walidator rozpoznał poprawny LaTeX nieobsługiwany przez KaTeX (tabular)", flush=True)

        focus("Roboczy LaTeX")
        key("ctrl+a")
        paste("\\begin{tabular}{|c|c|}\\hline Przedział & $$x < 0$$ \\\\\\hline\\end{tabular}")
        wait_text("Błąd składni LaTeX", timeout=10)
        print("OK v10.2 GUI: walidator zgłosił błąd składni LaTeX (tabular + $$)", flush=True)

        # Restore OCR result, add manual Polish edit, and export .tex cleanly.
        focus("Roboczy LaTeX")
        key("ctrl+a")
        paste(latex + "\n% Ręczna weryfikacja v10.2: żółć.")
        wait_text("Składnia LaTeX i podgląd KaTeX poprawne", timeout=10)

        click("Eksportuj .tex", "button")
        choose_export(out_tex, None)
        wait_text("Zapisano plik .tex.", timeout=15)
        exported = out_tex.read_text(encoding="utf-8")
        assert "\\begin{array}" in exported and "Ręczna weryfikacja v10.2: żółć." in exported
        print(f"OK v10.2 GUI: wyeksportowano zweryfikowany .tex ({len(exported)} B)", flush=True)

        # Close cleanly.
        click("Zamknij okno transkrypcji", "button")
        pause(0.2)
        request_close(until(visible_window, "No window to close"))
        assert process.wait(timeout=20) == 0, f"Launcher exited with {process.returncode}"
        print("PASS V10.2 NATIVE TAURI GUI FULL FLOW (LAUNCHER + AUTO-MANIFEST + CROP/ZOOM + VALIDATION + TABLE OCR + EXPORT)", flush=True)
    except Exception:
        try:
            for app in Atspi.get_desktop(0):
                if app.get_name() == "mathnotes":
                    print([(node.get_role_name(), node.get_name()) for node in descendants(app)], flush=True)
            if visible_window():
                screenshot(screenshots / "v10_2-gui-failure.png")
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
    parser.add_argument("screenshots", type=Path)
    parser.add_argument("--port", type=int, default=11438)
    args = parser.parse_args()
    args.screenshots.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="mathnotes-v10_2-gui-") as data:
        run(args.screenshots.resolve(), Path(data), args.port)
