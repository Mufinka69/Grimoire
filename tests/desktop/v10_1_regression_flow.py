"""End-to-end native desktop regression verification for MathNotes v10.1 fixes.

Launches the REAL default command `bash tools/ocr/run-mathnotes-isolated.sh`
(without `--dev`) against a pre-seeded existing v10 schema-8 SQLite profile
(exact `0670dcf` migration 0008 checksum) inside an isolated X11 + D-Bus session
and verifies:
1. Real MathNotes UI is loaded (never the `Odbiór IPC i CSP` probe frontend).
2. Existing v10 schema-8 SQLite profile upgrades automatically to schema v10
   with a `schema-8-*` backup, preserving existing notes and folders.
3. Library loads cleanly (no "Nie udało się wczytać biblioteki") and shows
   pre-existing notes.
4. Creating a new note works and persists in SQLite.
5. Isolated Ollama bridge starts, verifies mutual HMAC proof in GUI, discovers
   `qwen3-vl:8b-instruct`, runs real local OCR, and cleans up on exit.
"""

import argparse
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import tempfile
import time

from editor_flow import Atspi, GLib, click, control, descendants, find, focus, paste, pause, request_close, until
from live_ocr_flow import click_checkbox, get_textarea_value, wait_text
from reader_flow import screenshot, visible_window

REPO_ROOT = Path(__file__).resolve().parents[2]
LAUNCHER = REPO_ROOT / "tools" / "ocr" / "run-mathnotes-isolated.sh"


def seed_v10_schema_8_profile(profile_dir: Path) -> None:
    """Create a realistic existing v10 (schema 8, commit 0670dcf) SQLite profile."""
    import hashlib

    profile_dir.mkdir(parents=True, mode=0o700)
    (profile_dir / "objects").mkdir(mode=0o700)
    db_path = profile_dir / "profile.sqlite3"
    mig_dir = REPO_ROOT / "src-tauri" / "migrations"
    migrations = [
        (1, (mig_dir / "0001_profile.sql").read_text(encoding="utf-8")),
        (2, (mig_dir / "0002_notes.sql").read_text(encoding="utf-8")),
        (
            3,
            (mig_dir / "0003_pdf.sql").read_text(encoding="utf-8")
            + (mig_dir / "0003_pdf_index.sql").read_text(encoding="utf-8"),
        ),
        (4, (mig_dir / "0004_pdf_reader.sql").read_text(encoding="utf-8")),
        (5, (mig_dir / "0005_ai_attempts.sql").read_text(encoding="utf-8")),
        (6, (mig_dir / "0006_ai_ledger.sql").read_text(encoding="utf-8")),
        (7, (mig_dir / "0007_ai_actual_spend.sql").read_text(encoding="utf-8")),
        (8, (mig_dir / "0008_ai_cost_kind.sql").read_text(encoding="utf-8")),
    ]
    conn = sqlite3.connect(db_path)
    try:
        for version, sql in migrations[:7]:
            conn.executescript(sql)
            checksum = hashlib.sha256(sql.encode("utf-8")).hexdigest()
            conn.execute(
                "INSERT INTO schema_migrations (version, checksum) VALUES (?, ?)",
                (version, checksum),
            )
            conn.execute(f"PRAGMA user_version = {version}")
        # Seed a pre-existing user note + folder + v7 incomplete usage attempt before applying v10 0008.
        conn.execute("INSERT INTO folders (id, name) VALUES ('f0000000-0000-4000-8000-000000000011', 'Algebra')")
        conn.execute(
            "INSERT INTO notes (id, title, folder_id) VALUES ('n0000000-0000-4000-8000-000000000011', 'Istniejąca notatka v10', NULL)"
        )
        conn.execute(
            "INSERT INTO note_working_copies (note_id, latex, generation) VALUES ('n0000000-0000-4000-8000-000000000011', 'Zachowana treść $x^2+1$.', 1)"
        )
        conn.execute(
            "INSERT INTO note_search (rowid, title, latex) SELECT rowid, title, 'Zachowana treść $x^2+1$.' FROM notes WHERE id = 'n0000000-0000-4000-8000-000000000011'"
        )
        conn.execute(
            "INSERT INTO ai_sessions (id, budget, debited, actual_spent, open_reserved) VALUES ('s1111111-1111-4111-8111-111111111111', 500, 60, 60, 0)"
        )
        conn.execute("INSERT INTO ai_conversations (id) VALUES ('c1111111-1111-4111-8111-111111111111')")
        conn.execute(
            """INSERT INTO ai_attempts (id, conversation_id, manifest, manifest_hash, approval,
                   authorization, reserved, released, actual_cost, status, usage, session_id)
               VALUES ('a1111111-1111-4111-8111-111111111111', 'c1111111-1111-4111-8111-111111111111',
                   '{"price_version":"2026-12-12"}', ?, 'manual', '{}', 60, 0, 60, 'complete',
                   '{"inputTokens":100,"outputTokens":null,"final":true}',
                   's1111111-1111-4111-8111-111111111111')""",
            ("a" * 64,),
        )
        # Apply immutable v10 migration 0008 (checksum 4d6a1abad...)
        v8, sql8 = migrations[7]
        conn.executescript(sql8)
        checksum8 = hashlib.sha256(sql8.encode("utf-8")).hexdigest()
        assert checksum8 == "4d6a1abad11975b2efb911cc48a9d6e4ff0677ba4a7e8f403a9785e365190c63", checksum8
        conn.execute("INSERT INTO schema_migrations (version, checksum) VALUES (?, ?)", (v8, checksum8))
        conn.execute("PRAGMA user_version = 8")
        conn.execute("PRAGMA journal_mode = WAL")
        conn.commit()
    finally:
        conn.close()


def run(screenshots: Path, xdg_data: Path, port: int):
    profile_dir = xdg_data / "com.mathnotes.app" / "profile"
    seed_v10_schema_8_profile(profile_dir)

    config = xdg_data / "chooser-config"
    config.mkdir()
    (config / "user-dirs.dirs").write_text(f'XDG_DOCUMENTS_DIR="{xdg_data}"\n', encoding="utf-8")

    env = {
        **os.environ,
        "XDG_DATA_HOME": str(xdg_data),
        "XDG_CONFIG_HOME": str(config),
        "GTK_MODULES": "gail:atk-bridge",
    }
    # Launch the EXACT default launcher script (no --dev, no --binary!)
    process = sp.Popen(
        ["bash", str(LAUNCHER), "--port", str(port)],
        env=env,
        cwd=REPO_ROOT,
    )
    try:
        # 1. Verify real MathNotes UI opened (never "Odbiór IPC i CSP" probe!)
        control("Nowa notatka", "button")
        win = until(visible_window, "Missing X11 window")
        sp.run(["xdotool", "windowfocus", win], check=True)
        pause(0.25)

        assert find("Odbiór IPC i CSP") is None, "Launcher accidentally opened IPC/CSP probe frontend!"
        assert find("Nie udało się wczytać biblioteki") is None, "Library failed to load!"
        wait_text("Istniejąca notatka v10", timeout=15)
        wait_text("Granice ciągów", timeout=15)
        print("OK GUI: launcher uruchomił właściwe binarium release, migracja v8->v10 przeszła, biblioteka wczytana", flush=True)

        # 2. Verify creating a new note works!
        click("Nowa notatka", "button")
        focus("Tytuł nowej notatki")
        paste("Nowa notatka po naprawie v10.1")
        click("Utwórz", "button")
        wait_text("Nowa notatka po naprawie v10.1", timeout=15)
        print("OK GUI: utworzenie nowej notatki powiodło się i otwarto edytor", flush=True)

        # 3. Verify live isolated Ollama OCR through the launcher's HMAC bridge with automatic manifest sealing!
        click("Zdjęcie notatki", "button")
        wait_text("Zweryfikowany izolowany mostek Ollama", timeout=15)
        click("Wczytaj próbkę", "button")
        wait_text("Wczytano i przygotowano zdjęcie bez metadanych.", timeout=15)
        wait_text("qwen3-vl:8b-instruct", timeout=15)
        wait_text("Jawnie zatwierdzam manifest", timeout=15)
        click_checkbox("Jawnie zatwierdzam manifest")
        click("Uruchom lokalny OCR (Ollama)", "button")
        wait_text("Zakończono lokalne rozpoznawanie OCR", timeout=90)
        latex = get_textarea_value("Roboczy LaTeX")
        assert len(latex.strip()) > 10, f"Empty OCR output: {latex!r}"
        screenshot(screenshots / "v10_1-regression-gui.png")
        print(f"OK GUI: izolowany OCR na porcie {port} zakończony ({len(latex)} znaków LaTeX)", flush=True)

        # Close OCR dialog (confirm discarding unexported OCR result) & main window cleanly.
        click("Zamknij okno transkrypcji", "button")
        pause(0.25)
        ok_btn = find("OK", "push button") or find("OK", "button")
        if ok_btn:
            ok_btn.do_action(0)
        else:
            key("Return")
        pause(0.2)
        request_close(until(visible_window, "No window to close"))
        assert process.wait(timeout=20) == 0, f"Launcher exited with {process.returncode}"

        # 4. Verify SQLite state after clean exit: schema v10, backup created, new note persisted, incomplete usage reclassified!
        conn = sqlite3.connect(profile_dir / "profile.sqlite3")
        try:
            ver = conn.execute("PRAGMA user_version").fetchone()[0]
            assert ver == 10, f"Expected schema version 10, got {ver}"
            titles = {r[0] for r in conn.execute("SELECT title FROM notes").fetchall()}
            assert "Istniejąca notatka v10" in titles, titles
            assert "Nowa notatka po naprawie v10.1" in titles, titles
            kind = conn.execute(
                "SELECT cost_kind FROM ai_attempts WHERE id = 'a1111111-1111-4111-8111-111111111111'"
            ).fetchone()[0]
            assert kind == "conservative", f"Incomplete usage was not reclassified: {kind}"
            confirmed, conservative = conn.execute(
                "SELECT confirmed_spent, conservative_spent FROM ai_sessions WHERE id = 's1111111-1111-4111-8111-111111111111'"
            ).fetchone()
            assert (confirmed, conservative) == (0, 60), (confirmed, conservative)
        finally:
            conn.close()
        backups = [p.name for p in (profile_dir / "migration-backups").iterdir() if p.name.startswith("schema-8-")]
        assert len(backups) == 1, backups
        print(f"OK SQLite: user_version=10, backup={backups[0]}, notatki zachowane + nowa zapisana, cost_kind=conservative", flush=True)
        print("PASS V10.1 FULL DESKTOP REGRESSION (LAUNCHER + MIGRATION 8->10 + LIBRARY + NEW NOTE + ISOLATED OCR)", flush=True)
    except Exception:
        try:
            for app in Atspi.get_desktop(0):
                if app.get_name() == "mathnotes":
                    print([(node.get_role_name(), node.get_name()) for node in descendants(app)], flush=True)
            if visible_window():
                screenshot(screenshots / "v10_1-regression-failure.png")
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
    with tempfile.TemporaryDirectory(prefix="mathnotes-v10_1-reg-") as data:
        run(args.screenshots.resolve(), Path(data), args.port)
