"""Deterministic dataset inspection, 6/2/2 split assignment, and manifest builder.

Never mutates original files in private_ocr_dataset/images/ and never exports
image pixels or handwritten content.
"""

from __future__ import annotations

import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image

SUPPORTED_EXTS = {".jpg", ".jpeg", ".png", ".webp"}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def inspect_single_image(path: Path) -> dict[str, Any]:
    raw_bytes = path.read_bytes()
    digest = hashlib.sha256(raw_bytes).hexdigest()
    with Image.open(path) as im:
        width, height = im.size
        container_format = (im.format or "UNKNOWN").upper()
        exif = im.getexif()
        exif_orientation = int(exif.get(274, 1)) if exif else 1
        gray = np.asarray(im.convert("L"), dtype=np.float32)

    mean_lum = float(gray.mean())
    std_lum = float(gray.std())
    mh, mw = gray.shape[0] // 2, gray.shape[1] // 2
    q_means = [
        float(gray[:mh, :mw].mean()),
        float(gray[:mh, mw:].mean()),
        float(gray[mh:, :mw].mean()),
        float(gray[mh:, mw:].mean()),
    ]
    illum_span = round(max(q_means) - min(q_means), 2)
    thresh = mean_lum - 0.8 * std_lum
    ink = (gray < thresh).astype(np.float32)
    ink_ratio = round(float(ink.mean()), 4)
    row_var = float(ink.mean(axis=1).var())
    col_var = float(ink.mean(axis=0).var())
    proj_ratio = round(row_var / (col_var + 1e-9), 4)

    aspect_class = "landscape" if width > height else ("portrait" if height > width else "square")
    # Heuristic flag: landscape handwritten A4/notebook page or strongly vertical line projection
    likely_rotated_90 = (aspect_class == "landscape") or (proj_ratio < 0.20)

    return {
        "id": path.stem,
        "filename": path.name,
        "sha256": digest,
        "byteLength": len(raw_bytes),
        "containerFormat": container_format,
        "width": width,
        "height": height,
        "exifOrientation": exif_orientation,
        "aspectClass": aspect_class,
        "meanLuminance": round(mean_lum, 2),
        "stdLuminance": round(std_lum, 2),
        "illuminationSpan": illum_span,
        "inkRatio": ink_ratio,
        "rowColProjectionRatio": proj_ratio,
        "likelyRotated90": likely_rotated_90,
    }


def assign_deterministic_splits(
    items: list[dict[str, Any]],
    dev_count: int = 6,
    val_count: int = 2,
    final_count: int = 2,
) -> list[dict[str, Any]]:
    """Deterministically assign dev/val/final splits stratified by orientation,
    illumination unevenness, and sequence spread so every split is diverse.

    For the 10-page real dataset (and general N = dev + val + final), separates
    landscape/likely-rotated items from upright portrait items and distributes
    both strata proportionally across dev/val/final using spread indices.
    """
    total = len(items)
    if total != dev_count + val_count + final_count:
        raise ValueError(
            f"Expected {dev_count + val_count + final_count} images, found {total}"
        )

    ordered = sorted(items, key=lambda x: x["id"])
    landscape = [x for x in ordered if x["aspectClass"] == "landscape"]
    portrait = [x for x in ordered if x["aspectClass"] != "landscape"]

    assigned: dict[str, str] = {}

    def allocate_stratum(stratum: list[dict[str, Any]], need_val: int, need_final: int) -> None:
        # Spread picks across sorted sequence to cover diverse lecture sections
        n = len(stratum)
        if n == 0:
            return
        remaining = list(stratum)
        if need_final > 0 and remaining:
            # Pick late-middle items for final holdout
            step = max(1, len(remaining) // (need_final + 1))
            picks = []
            idx = len(remaining) - 1
            for _ in range(min(need_final, len(remaining))):
                picks.append(remaining[idx])
                idx = max(0, idx - step)
            for p in picks:
                assigned[p["id"]] = "final"
                remaining.remove(p)
        if need_val > 0 and remaining:
            # Pick middle items for validation
            picks = []
            for k in range(min(need_val, len(remaining))):
                pos = (k + 1) * len(remaining) // (need_val + 1)
                picks.append(remaining[pos])
            for p in picks:
                assigned[p["id"]] = "val"
                remaining.remove(p)
        for p in remaining:
            assigned[p["id"]] = "dev"

    # Distribute landscape (rotated-90) across all 3 splits when >= 3 exist
    l_final = 1 if len(landscape) >= 2 and final_count >= 1 else 0
    l_val = 1 if len(landscape) >= 3 and val_count >= 1 else 0
    allocate_stratum(landscape, need_val=l_val, need_final=l_final)

    p_final = final_count - sum(1 for v in assigned.values() if v == "final")
    p_val = val_count - sum(1 for v in assigned.values() if v == "val")
    allocate_stratum(portrait, need_val=p_val, need_final=p_final)

    result = []
    for item in ordered:
        copy = dict(item)
        copy["split"] = assigned[item["id"]]
        result.append(copy)

    # Sanity verify exact split counts
    counts = {s: sum(1 for x in result if x["split"] == s) for s in ("dev", "val", "final")}
    assert counts == {"dev": dev_count, "val": val_count, "final": final_count}, counts
    return result


def build_manifest(
    dataset_root: Path,
    *,
    dev_count: int = 6,
    val_count: int = 2,
    final_count: int = 2,
) -> dict[str, Any]:
    images_dir = dataset_root / "images"
    if not images_dir.is_dir():
        raise FileNotFoundError(f"Missing images directory: {images_dir}")

    image_files = sorted(
        p for p in images_dir.iterdir()
        if p.is_file() and p.suffix.lower() in SUPPORTED_EXTS
    )
    inspected = [inspect_single_image(p) for p in image_files]
    split_items = assign_deterministic_splits(
        inspected, dev_count=dev_count, val_count=val_count, final_count=final_count
    )

    manifest = {
        "schemaVersion": "real-ocr-manifest-v1",
        "datasetId": "private-handwritten-math-v10.2",
        "createdAt": datetime.now(timezone.utc).isoformat(),
        "policy": {
            "originalsReadOnly": True,
            "gitignored": True,
            "holdoutSplit": "final",
            "holdoutNeverUsedInOptimization": True,
            "localIsolatedOllamaOnly": True,
            "referenceDir": "private_ocr_dataset/reference/",
        },
        "splits": {
            "dev": [x["id"] for x in split_items if x["split"] == "dev"],
            "val": [x["id"] for x in split_items if x["split"] == "val"],
            "final": [x["id"] for x in split_items if x["split"] == "final"],
        },
        "items": split_items,
    }

    manifest_path = dataset_root / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    # Ensure reference directory exists with a local schema template
    ref_dir = dataset_root / "reference"
    ref_dir.mkdir(parents=True, exist_ok=True)
    return manifest


def verify_originals_intact(dataset_root: Path) -> tuple[bool, list[str]]:
    manifest_path = dataset_root / "manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    errors: list[str] = []
    for item in manifest["items"]:
        img_path = dataset_root / "images" / item["filename"]
        if not img_path.is_file():
            errors.append(f"Missing original image: {item['filename']}")
            continue
        actual_sha = sha256_file(img_path)
        if actual_sha != item["sha256"]:
            errors.append(
                f"Original image modified ({item['filename']}): expected {item['sha256'][:12]}, got {actual_sha[:12]}"
            )
    return (len(errors) == 0, errors)
