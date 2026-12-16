"""Real handwritten math notes OCR benchmark harness (v10.2).

Strictly local, offline, and privacy-preserving:
- Original images in private_ocr_dataset/images/ are read-only and never modified.
- All private artifacts (manifest, variants, raw model runs, references) stay
  strictly inside private_ocr_dataset/ (gitignored).
- Only anonymized aggregate technical metrics are emitted for repository reports.
"""
