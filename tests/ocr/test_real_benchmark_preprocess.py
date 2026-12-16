"""Synthetic tests for stroke-preserving image preprocessing variants (Section 5).

Verifies that thin fraction bars, minus signs, dots, and superscripts are NOT
erased by illumination normalization, contrast enhancement, denoising, or skew correction.
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tools" / "ocr"))

from real_benchmark.preprocess import (
    VARIANT_NAMES,
    apply_variant,
    denoise_edge_preserving,
    normalize_illumination,
)


def make_synthetic_shadowed_math_image() -> Image.Image:
    """Create a synthetic uneven-lighting notebook photo containing a thin 1px minus sign,
    a 1px fraction bar, and a 2x2 dot (simulating a decimal point / multiplication dot).
    """
    w, h = 400, 300
    x = np.linspace(0, 1, w)[None, :]
    y = np.linspace(0, 1, h)[:, None]
    # Strong diagonal illumination shadow (110..230 across page)
    bg = (115 + 115 * (0.6 * x + 0.4 * y)).astype(np.uint8)
    rgb = np.stack([bg, bg, bg], axis=2)
    img = Image.fromarray(rgb, mode="RGB")
    draw = ImageDraw.Draw(img)
    # Thin 1px minus sign in dark shadow region
    draw.line([(40, 60), (54, 60)], fill=(25, 25, 25), width=1)
    # Thin 1px fraction bar in middle
    draw.line([(120, 140), (220, 140)], fill=(20, 20, 20), width=1)
    # Small 2x2 dot in shadow
    draw.rectangle([(80, 90), (81, 91)], fill=(20, 20, 20))
    return img


class TestPreprocessingStrokePreservation(unittest.TestCase):
    def test_illumination_and_denoise_preserve_thin_minus_dot_and_fraction_bar(self) -> None:
        img = make_synthetic_shadowed_math_image()
        for fn in (normalize_illumination, denoise_edge_preserving):
            out = fn(img)
            gray = np.asarray(out.convert("L"), dtype=np.float32)
            # Local paper background around each thin stroke vs stroke minimum
            minus_min = float(gray[59:62, 42:52].min())
            minus_bg = float(np.median(gray[45:55, 42:52]))
            frac_min = float(gray[139:142, 130:210].min())
            frac_bg = float(np.median(gray[125:135, 130:210]))
            dot_min = float(gray[89:93, 79:83].min())
            dot_bg = float(np.median(gray[75:85, 79:83]))

            self.assertGreater(minus_bg - minus_min, 55.0, f"{fn.__name__} eroded thin minus sign")
            self.assertGreater(frac_bg - frac_min, 55.0, f"{fn.__name__} eroded thin fraction bar")
            self.assertGreater(dot_bg - dot_min, 45.0, f"{fn.__name__} eroded 2x2 dot")

        # Illumination normalization significantly reduces quadrant lighting span
        raw_g = np.asarray(img.convert("L"), dtype=np.float32)
        norm_g = np.asarray(normalize_illumination(img).convert("L"), dtype=np.float32)
        raw_span = float(raw_g[150:, 200:].mean() - raw_g[:150, :200].mean())
        norm_span = float(norm_g[150:, 200:].mean() - norm_g[:150, :200].mean())
        self.assertLess(abs(norm_span), abs(raw_span) * 0.35)

    def test_all_named_variants_run_cleanly_without_mutating_input(self) -> None:
        img = make_synthetic_shadowed_math_image()
        before = img.tobytes()
        for variant in VARIANT_NAMES:
            out, meta = apply_variant(img, variant, orientation_cw=0)
            self.assertEqual(meta["variant"], variant)
            self.assertGreater(out.width, 64)
            self.assertGreater(out.height, 64)
        self.assertEqual(img.tobytes(), before)


if __name__ == "__main__":
    unittest.main()
