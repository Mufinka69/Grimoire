"""Native OCR with a synthetic image in a network namespace, zero cloud budget."""
import argparse
import os
from pathlib import Path
import socket
import sqlite3
import subprocess as sp
import tempfile

from editor_flow import control, key, pause, until
from live_ocr_flow import click_checkbox, get_textarea_value, wait_text
from reader_flow import click, screenshot, visible_window


def run(binary: Path, images: Path, profile: Path):
    assert {name for _, name in socket.if_nameindex()} == {"lo"}, "Require offline namespace"
    env = dict(os.environ, XDG_DATA_HOME=str(profile), XDG_CONFIG_HOME=str(profile),
               GTK_MODULES="gail:atk-bridge", MATHNOTES_CLOUD_OCR_BUDGET_MICROUSD="0",
               MATHNOTES_CLOUD_OCR_REQUEST_MICROUSD="0")
    for name in ("MATHNOTES_OLLAMA_URL", "MATHNOTES_OLLAMA_TOKEN_FILE", "MATHNOTES_OLLAMA_REQUIRE_ISOLATED"):
        env.pop(name, None)
    process = sp.Popen([str(binary.resolve())], env=env)
    try:
        control("Zdjęcie notatki", "button")
        sp.run(["xdotool", "windowfocus", until(visible_window, "Missing X11 window")], check=True)
        click("Zdjęcie notatki", "button")
        click("Wczytaj próbkę", "button")
        wait_text("Wczytano i przygotowano zdjęcie")
        click("Pokaż transkrypcję testową", "button")
        wait_text("Wczytano deterministyczną transkrypcję")
        original = get_textarea_value("Roboczy LaTeX")
        assert original.strip()
        combo = control("Dostawca i model OCR", "combo box")
        combo.grab_focus()
        key("Home")
        # Catalog has deterministic models then local candidates. Select first OpenAI model.
        for _ in range(7):
            key("Down")
        pause(.5)
        wait_text("Chmura · api.openai.com")
        wait_text("Jawnie zatwierdzam wysłanie kadru")
        wait_text("Budżet sesji 0,0000 USD")
        images.mkdir(parents=True, exist_ok=True)
        screenshot(images / "cloud-ocr-zero-budget.png")
        click("Wyślij do wybranego modelu", "button")
        wait_text("Zaznacz ręczne zatwierdzenie")
        click_checkbox("Jawnie zatwierdzam wysłanie kadru")
        click("Wyślij do wybranego modelu", "button")
        wait_text("Skonfiguruj klucz API i dodatni limit kosztu")
        assert get_textarea_value("Roboczy LaTeX") == original
        screenshot(images / "cloud-ocr-blocked.png")
        db = profile / "com.mathnotes.app/profile/profile.sqlite3"
        with sqlite3.connect(f"file:{db}?mode=ro", uri=True) as conn:
            assert conn.execute("SELECT COUNT(*) FROM ai_attempts").fetchone()[0] == 0
        print("PASS native offline cloud manifest, zero budget, no attempt, retained OCR draft", flush=True)
    finally:
        process.terminate()
        process.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("images", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="mathnotes-native-cloud-") as directory:
        run(args.binary, args.images, Path(directory))
