"""Native OCR with a synthetic image in a network namespace, zero cloud budget."""
import argparse
import os
from pathlib import Path
import socket
import sqlite3
import subprocess as sp
import tempfile

from editor_flow import Atspi, control, descendants, find, key, paste, pause, until
from live_ocr_flow import click_checkbox, get_textarea_value, wait_text
from reader_flow import click, screenshot, visible_window


def run(binary: Path, images: Path, profile: Path, native_consent=False):
    assert {name for _, name in socket.if_nameindex()} == {"lo"}, "Require offline namespace"
    env = dict(os.environ, XDG_DATA_HOME=str(profile), XDG_CONFIG_HOME=str(profile),
               GTK_MODULES="gail:atk-bridge", MATHNOTES_CLOUD_OCR_BUDGET_MICROUSD="0",
               MATHNOTES_CLOUD_OCR_REQUEST_MICROUSD="0")
    for name in ("MATHNOTES_OLLAMA_URL", "MATHNOTES_OLLAMA_TOKEN_FILE", "MATHNOTES_OLLAMA_REQUIRE_ISOLATED"):
        env.pop(name, None)
    keyring = None
    if native_consent:
        # Disposable keyring, in the test's private D-Bus session and temporary home.
        env.update(HOME=str(profile), MATHNOTES_CLOUD_OCR_BUDGET_MICROUSD="500000",
                   MATHNOTES_CLOUD_OCR_REQUEST_MICROUSD="500000")
        for name in ("XDG_CACHE_HOME", "XDG_RUNTIME_DIR"):
            path = profile / name.lower()
            path.mkdir(mode=0o700)
            env[name] = str(path)
        env.pop("GNOME_KEYRING_CONTROL", None)
        keyring = sp.Popen(["gnome-keyring-daemon", "--unlock", "--components=secrets", "--foreground"],
                           env=env, stdin=sp.PIPE, stdout=sp.DEVNULL, stderr=sp.DEVNULL)
        keyring.stdin.write(b"mathnotes-v1041-synthetic-passphrase\n")
        keyring.stdin.close()
        def private_keyring_owns_service():
            result = sp.run(["gdbus", "call", "--session", "--dest", "org.freedesktop.DBus",
                             "--object-path", "/org/freedesktop/DBus", "--method",
                             "org.freedesktop.DBus.GetConnectionUnixProcessID", "org.freedesktop.secrets"],
                            env=env, capture_output=True, text=True)
            return result.returncode == 0 and result.stdout.strip() == f"(uint32 {keyring.pid},)"
        try:
            until(private_keyring_owns_service, "Private keyring does not own Secret Service")
        except Exception:
            keyring.terminate()
            keyring.wait(timeout=10)
            raise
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
        if native_consent:
            key_field = until(lambda: find("Klucz API", "password text") or find("Klucz API", "entry"),
                              "Missing API key input")
            assert key_field.grab_focus()
            paste("mathnotes-v1041-synthetic-api-key")
            click("Zapisz klucz", "button")
            wait_text("klucz: zapisany w systemie")
            wait_text("Jawnie zatwierdzam wysłanie kadru")
            click_checkbox("Jawnie zatwierdzam wysłanie kadru")
            click("Kadruj myszą", "toggle button")
            canvas = control("Podgląd przygotowanego zdjęcia do wysłania")
            canvas.scroll_to(Atspi.ScrollType.ANYWHERE)
            pause(.2)
            bounds = canvas.get_extents(Atspi.CoordType.SCREEN)
            assert bounds.width > 80 and bounds.height > 80
            sp.run(["xdotool", "mousemove", str(bounds.x + bounds.width // 5), str(bounds.y + bounds.height // 5),
                    "mousedown", "1", "mousemove", "--sync", str(bounds.x + bounds.width * 3 // 5),
                    str(bounds.y + bounds.height * 3 // 5), "mouseup", "1"], check=True)
            wait_text("Zaznaczony kadr:", timeout=10)
            click("Wyślij do wybranego modelu", "button")
            wait_text("Zastosuj lub anuluj niezastosowany kadr", timeout=10)
            assert find("Potwierdź wysłanie zdjęcia do API") is None
            click("Anuluj zaznaczenie", "button")
            click_checkbox("Jawnie zatwierdzam wysłanie kadru")
            click("Wyślij do wybranego modelu", "button")
            control("Wyślij zdjęcie")
            wait_text("Potwierdź wysłanie zdjęcia do API")
            wait_text("SHA-256:")
            assert control("Pokaż obraz w pełnym rozmiarze", "check box").do_action(0)
            # GTK's dialog is a separate accessible window. Activate its own
            # Cancel button, not the OCR workspace's identically named button.
            dialog = control("Potwierdź wysłanie zdjęcia do API")
            dismiss = next(node for node in descendants(dialog) if node.get_name() == "Anuluj")
            assert dismiss.do_action(0)
            wait_text("Anulowano żądanie OCR")
            assert get_textarea_value("Roboczy LaTeX") == original
            db = profile / "com.mathnotes.app/profile/profile.sqlite3"
            with sqlite3.connect(f"file:{db}?mode=ro", uri=True) as conn:
                assert conn.execute("SELECT COUNT(*) FROM ai_attempts").fetchone()[0] == 0
            print("PASS native pending crop blocked, native cloud confirmation refused, synthetic keyring, no attempt, retained draft", flush=True)
            return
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
    except Exception:
        for app in Atspi.get_desktop(0):
            if app.get_name() == "mathnotes":
                print([(node.get_role_name(), node.get_name()) for node in descendants(app)], flush=True)
        raise
    finally:
        process.terminate()
        process.wait(timeout=10)
        if keyring is not None:
            keyring.terminate()
            keyring.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("images", type=Path)
    parser.add_argument("--native-consent", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="mathnotes-native-cloud-") as directory:
        run(args.binary, args.images, Path(directory), args.native_consent)
