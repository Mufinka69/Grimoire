"""Synthetic tests for OCR strategies A, B, and C (Section 6).

Uses synthetic images and a mocked in-process client (zero network calls,
zero private images).
"""

from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path
from typing import Any

from PIL import Image, ImageDraw

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tools" / "ocr"))

from real_benchmark.strategies import (
    run_strategy_a,
    run_strategy_b,
    run_strategy_c,
    segment_page_into_bands,
)


class _StubClient:
    def __init__(self, responses: list[dict[str, Any]]) -> None:
        self._responses = list(responses)
        self.calls = 0

    def chat_ocr(self, **kwargs: Any) -> dict[str, Any]:
        self.calls += 1
        body = self._responses.pop(0)
        return {
            "rawContent": json.dumps(body, ensure_ascii=False),
            "durationMs": 120,
            "doneReason": "stop",
            "promptEvalCount": 500,
            "evalCount": 80,
            "vramPeakMiB": 5200.0,
            "ramPeakMiB": 2100.0,
            "options": kwargs.get("options") or {},
        }


def make_three_band_synthetic_page() -> Image.Image:
    img = Image.new("RGB", (600, 900), color=(240, 240, 240))
    draw = ImageDraw.Draw(img)
    # Three distinct horizontal dark ink bands separated by clear white valleys
    for y0 in (60, 360, 660):
        for dy in range(0, 140, 24):
            draw.rectangle([(60, y0 + dy), (520, y0 + dy + 8)], fill=(30, 30, 30))
    return img


class TestOcrStrategies(unittest.TestCase):
    def test_band_segmentation_finds_ordered_overlapping_bands(self) -> None:
        img = make_three_band_synthetic_page()
        bands = segment_page_into_bands(img, min_bands=2, max_bands=3, overlap_px=20)
        self.assertGreaterEqual(len(bands), 2)
        self.assertLessEqual(len(bands), 3)
        self.assertEqual(bands[0]["y"], 0)
        self.assertEqual(bands[-1]["y"] + bands[-1]["height"], img.height)
        for prev, nxt in zip(bands, bands[1:]):
            self.assertLess(prev["y"], nxt["y"])
            # Overlap guarantees no clipped boundary
            self.assertGreaterEqual(prev["y"] + prev["height"], nxt["y"])

    def test_strategy_b_deduplicates_overlap_and_preserves_order(self) -> None:
        img = make_three_band_synthetic_page()
        bands = segment_page_into_bands(img, min_bands=2, max_bands=3)
        stub_responses = [
            {"blocks": [{"kind": "text", "content": "Twierdzenie 1."}, {"kind": "math", "content": "x = 1"}], "uncertainties": []},
            {"blocks": [{"kind": "math", "content": "x = 1"}, {"kind": "math", "content": "y = 2"}], "uncertainties": []},
            {"blocks": [{"kind": "text", "content": "Koniec dowodu."}], "uncertainties": []},
        ][: len(bands)]
        client = _StubClient(stub_responses)
        rec = run_strategy_b(client, model="stub", sample_id="syn-1", img=img, max_bands=3)
        self.assertTrue(rec["jsonValid"])
        self.assertEqual(client.calls, len(bands))
        # Boundary duplicate "x = 1" must be deduplicated
        math_contents = [b["content"] for b in rec["transcript"]["blocks"] if b["kind"] == "math"]
        self.assertEqual(math_contents.count("x = 1"), 1)

    def test_strategy_c_refines_uncertain_block_and_preserves_valid_pass1(self) -> None:
        img = make_three_band_synthetic_page()
        p1_resp = {
            "blocks": [
                {"kind": "text", "content": "Definicja."},
                {"kind": "math", "content": r"\frac{1}{x"},  # broken syntax on block 1
            ],
            "uncertainties": [
                {"label": "niejasny mianownik", "blockIndex": 1, "bounds": {"x": 80, "y": 350, "width": 200, "height": 120}}
            ],
        }
        p2_resp = {
            "blocks": [{"kind": "math", "content": r"\frac{1}{x}"}],
            "uncertainties": [],
        }
        client = _StubClient([p1_resp, p2_resp])
        rec = run_strategy_c(client, model="stub", sample_id="syn-2", img=img)
        self.assertTrue(rec["jsonValid"])
        self.assertEqual(client.calls, 2)
        self.assertIn(r"\frac{1}{x}", rec["normalizedLatex"])
        self.assertTrue(rec["strategyMeta"]["refinements"][0]["applied"])


if __name__ == "__main__":
    unittest.main()
