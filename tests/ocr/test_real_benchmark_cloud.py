"""Cloud benchmark import and scoring use only a synthetic temporary ledger."""
import hashlib
import json
from pathlib import Path
import sqlite3
from contextlib import closing
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "ocr"))

from real_benchmark.cloud import compare_cloud_runs, import_cloud_run
from real_benchmark.metrics import score_pair


class CloudBenchmarkTest(unittest.TestCase):
    def test_import_uses_manual_manifest_and_frozen_split(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "manifest.json").write_text(json.dumps({"items": [
                {"id": "sample", "split": "dev"}, {"id": "held", "split": "final"},
            ]}))
            db_path = root / "synthetic.sqlite"
            prepared_hash = "b" * 64
            manifest = json.dumps({
                "attempt": "a", "target": {"provider": "openai", "recipient": "api.openai.com", "model": "gpt-6.2-sol"},
                "imageSha256": prepared_hash, "width": 100, "height": 100,
                "policyVersion": "ocr-math-transcribe-v3", "schemaVersion": "ordered-blocks-pixel-rect-v1",
                "outputCap": 4096, "priceVersion": "2026-12-18",
            })
            raw = json.dumps({"blocks": [{"kind": "math", "content": r"\frac{1}{2}"}], "uncertainties": []})
            response = json.dumps({
                "format": "ocr-structured-response-v1", "rawModelResponse": raw,
                "rawLatex": r"$\frac{1}{2}$", "latex": r"$\frac{1}{2}$", "durationMs": 25,
            })
            with closing(sqlite3.connect(db_path)) as db:
                db.execute("""CREATE TABLE ai_attempts(id, manifest, manifest_hash, approval,
                    status, response, usage, reserved, actual_cost, cost_kind, failure)""")
                db.execute("INSERT INTO ai_attempts VALUES (?,?,?,?,?,?,?,?,?,?,?)", (
                    "a", manifest, hashlib.sha256(manifest.encode()).hexdigest(), "manual",
                    "complete", response, '{"inputTokens":100,"outputTokens":20,"final":true}',
                    800, 400, "confirmed", None,
                ))
                db.commit()
            mapping = [{"sampleId": "sample", "attemptId": "a", "preparedSha256": prepared_hash}]
            run = import_cloud_run(root, db_path, mapping, "dev")
            self.assertFalse(run["referenceAccuracyDeclared"])
            self.assertEqual(run["results"][0]["costMicrousd"], 400)
            self.assertEqual(run["results"][0]["durationMs"], 25)
            self.assertEqual(compare_cloud_runs([run])[0]["reportedCostMicrousd"], 400)
            with self.assertRaises(ValueError):
                compare_cloud_runs([run, run])
            with self.assertRaises(ValueError):
                import_cloud_run(root, db_path, mapping, "final")
            with self.assertRaises(ValueError):
                import_cloud_run(root, db_path, [{**mapping[0], "preparedSha256": "c" * 64}], "dev")

    def test_fraction_structure_preserves_mathematical_changes(self):
        reference = r"$\frac{1}{\frac{a}{b}}$"
        self.assertEqual(score_pair(reference, reference)["fractions"]["f1"], 1.0)
        changed = score_pair(reference, r"$\frac{1}{\frac{b}{a}}$")
        self.assertLess(changed["fractions"]["f1"], 1.0)
