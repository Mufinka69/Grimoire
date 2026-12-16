"""Synthetic unit tests for v10.2 OCR benchmark metrics, dataset splitting, and reference importer.

Uses strictly synthetic fixtures (zero private notes, zero network calls).
"""

from __future__ import annotations

import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tools" / "ocr"))

from real_benchmark.dataset import assign_deterministic_splits, build_manifest, verify_originals_intact
from real_benchmark.metrics import (
    canonicalize_latex,
    score_pair,
    validate_latex_batch,
)
from real_benchmark.reference_import import load_references


class TestRealBenchmarkMetrics(unittest.TestCase):
    def test_syntactic_equivalence_vs_mathematical_change(self) -> None:
        ref = r"Niech $x \leq 2$ oraz $A^{+} = \dfrac{1}{2} x^{2} - y_{1}$."
        equiv = r"Niech $x \le 2$ oraz $A^+ = \frac{1}{2} x^2 - y_1$."
        changed = r"Niech $x \ge 2$ oraz $A^+ = \frac{1}{2} x^3 + y_1$."

        s_equiv = score_pair(ref, equiv)
        s_changed = score_pair(ref, changed)

        self.assertEqual(s_equiv["cerWer"]["cerCanonical"], 0.0)
        self.assertGreater(s_equiv["cerWer"]["cerRaw"], 0.0)
        self.assertEqual(s_equiv["plusMinusSigns"]["f1"], 1.0)
        self.assertEqual(s_equiv["subscripts"]["f1"], 1.0)
        self.assertEqual(s_equiv["superscripts"]["f1"], 1.0)

        # Mathematical meaning changes (inequality flipped, exponent changed, sign flipped) MUST penalize
        self.assertGreater(s_changed["cerWer"]["cerCanonical"], 0.0)
        self.assertLess(s_changed["plusMinusSigns"]["f1"], 1.0)
        self.assertLess(s_changed["superscripts"]["f1"], 1.0)

    def test_matrix_and_piecewise_and_order_metrics(self) -> None:
        ref = (
            "Definicja rzutu.\n\n"
            r"\[\begin{pmatrix} 1 & -2 \\ 0 & 3 \end{pmatrix}\]"
            "\n\n"
            r"\[\begin{cases} 0 & x < 0 \\ 1 & x \ge 0 \end{cases}\]"
            "\n\n% [nieczytelne: zamazany indeks]"
        )
        hyp_good = (
            "Definicja rzutu.\n\n"
            r"\[\begin{pmatrix} 1 & -2 \\ 0 & 3 \end{pmatrix}\]"
            "\n\n"
            r"\[\begin{cases} 0 & x < 0 \\ 1 & x \geq 0 \end{cases}\]"
            "\n\n% [nieczytelne: nieczytelny indeks]"
        )
        hyp_bad_mat_and_order = (
            r"\[\begin{cases} 0 & x < 0 \\ 1 & x > 0 \end{cases}\]"
            "\n\n"
            r"\[\begin{pmatrix} 1 & 2 \\ 0 & 9 \end{pmatrix}\]"
            "\n\nDefinicja rzutu."
        )

        good = score_pair(ref, hyp_good)
        self.assertEqual(good["matrices"]["dimensionMatches"], 1)
        self.assertEqual(good["matrices"]["cellAccuracy"], 1.0)
        self.assertEqual(good["piecewise"]["conditionF1"], 1.0)
        self.assertEqual(good["blockOrder"]["orderPreservation"], 1.0)
        self.assertTrue(good["illegibleMarking"]["markedWhenNeeded"])

        bad = score_pair(ref, hyp_bad_mat_and_order)
        self.assertEqual(bad["matrices"]["cellAccuracy"], 0.5)
        self.assertLess(bad["piecewise"]["conditionF1"], 1.0)
        self.assertLess(bad["blockOrder"]["orderPreservation"], 1.0)
        self.assertFalse(bad["illegibleMarking"]["markedWhenNeeded"])

    def test_batch_latex_validator_bridge(self) -> None:
        res = validate_latex_batch([
            {"id": "ok", "latex": r"\[\frac{a_1}{b^2} \le \infty\]"},
            {"id": "bad", "latex": r"\[\frac{a}{b\]"},
        ])
        self.assertTrue(res["ok"]["syntaxValid"])
        self.assertTrue(res["ok"]["katexRenderClean"])
        self.assertFalse(res["bad"]["syntaxValid"])

    def test_deterministic_split_and_reference_importer_rejects_qwen(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            img_dir = root / "images"
            img_dir.mkdir()
            for i in range(1, 11):
                size = (160, 120) if i in (4, 5, 7) else (120, 160)
                im = Image.new("RGB", size, color=(220 - i * 5, 220 - i * 5, 220 - i * 5))
                im.save(img_dir / f"page-{i:02d}.png")

            manifest = build_manifest(root)
            self.assertEqual(len(manifest["splits"]["dev"]), 6)
            self.assertEqual(len(manifest["splits"]["val"]), 2)
            self.assertEqual(len(manifest["splits"]["final"]), 2)
            # Each split gets one of the 3 landscape images
            by_id = {x["id"]: x for x in manifest["items"]}
            for split_name in ("dev", "val", "final"):
                landscapes = [i for i in manifest["splits"][split_name] if by_id[i]["aspectClass"] == "landscape"]
                self.assertEqual(len(landscapes), 1, f"Split {split_name} should include 1 landscape image")

            ok, errs = verify_originals_intact(root)
            self.assertTrue(ok, errs)

            # Pending before any reference files exist
            pending = load_references(root)
            self.assertEqual(pending["status"], "reference_pending")
            self.assertFalse(pending["canDeclareAccuracy"])

            # Reject Qwen-generated reference
            ref_dir = root / "reference"
            (ref_dir / "page-01.json").write_text(
                json.dumps({
                    "id": "page-01",
                    "sourceSha256": by_id["page-01"]["sha256"],
                    "annotator": "qwen3-vl:8b-instruct",
                    "ownerVerified": True,
                    "latex": "x = 1",
                }),
                encoding="utf-8",
            )
            rejected = load_references(root)
            self.assertFalse(rejected["canDeclareAccuracy"])
            self.assertTrue(any("qwen" in e.lower() for e in rejected["errors"]))

            # Accept owner-verified independent reference with exact SHA-256
            (ref_dir / "page-01.json").write_text(
                json.dumps({
                    "id": "page-01",
                    "sourceSha256": by_id["page-01"]["sha256"],
                    "annotator": "chatgpt-external-reviewer",
                    "ownerVerified": True,
                    "latex": r"\[x = 1\]",
                }),
                encoding="utf-8",
            )
            ready = load_references(root)
            self.assertEqual(ready["status"], "reference_ready")
            self.assertTrue(ready["canDeclareAccuracy"])
            self.assertEqual(ready["ownerVerifiedCount"], 1)


if __name__ == "__main__":
    unittest.main()
