"""Experimental OCR strategies A, B, and C for real handwritten math notes (Section 6).

A. `A_full_page`: Single-pass full-page transcription.
B. `B_block_segmented`: Layout-aware horizontal band/block segmentation preserving
   tall structures (matrices, piecewise cases, fraction towers) with generous
   overlap padding, block-by-block transcription, and reading-order reassembly.
C. `C_hybrid_refine`: Full-page pass (A) followed by targeted crop re-transcription
   of difficult/uncertain/syntax-failing regions, safely merged without losing
   reading order or valid Pass-1 output.
"""

from __future__ import annotations

import hashlib
import json
from typing import Any

import numpy as np
from PIL import Image

from .metrics import canonicalize_latex, extract_matrices, extract_piecewise_conditions, validate_latex_batch
from .preprocess import normalize_illumination
from .runner import (
    IsolatedOllamaClient,
    OCR_JSON_SCHEMA,
    PROMPT_V3_SYSTEM,
    image_to_clean_png_bytes,
    normalize_latex_safe,
    parse_and_enrich_ocr_response,
    render_raw_latex,
)


def segment_page_into_bands(
    img: Image.Image,
    *,
    min_bands: int = 2,
    max_bands: int = 4,
    overlap_px: int = 24,
) -> list[dict[str, int]]:
    """Segment a handwritten math page into 2..max_bands ordered horizontal bands
    by locating low-ink valleys while avoiding splits through tall matrices or
    multi-line formulas. Every returned crop dict has `{x, y, width, height}`.
    """
    w, h = img.size
    if h < 320:
        return [{"x": 0, "y": 0, "width": w, "height": h}]

    # Use illumination-normalized grayscale strictly for valley detection (not modifying img)
    norm = normalize_illumination(img)
    gray = np.asarray(norm.convert("L"), dtype=np.float32)
    # Ignore 4% outer margin noise when projecting ink density
    mx = max(4, int(w * 0.04))
    my = max(4, int(h * 0.02))
    inner = gray[my : h - my, mx : w - mx]
    thresh = float(np.percentile(inner, 25)) * 0.72 + float(np.median(inner)) * 0.28
    thresh = min(thresh, float(inner.mean()) - 0.6 * float(inner.std()))
    ink = (inner < thresh).astype(np.float32)

    # Row ink density smoothed with small window
    row_density = ink.mean(axis=1)
    kernel = np.ones(11, dtype=np.float32) / 11.0
    smooth = np.convolve(row_density, kernel, mode="same")

    # Find candidate valley midpoints where smoothed density is very low
    valley_thresh = max(0.008, float(np.percentile(smooth, 15)) * 1.35)
    is_valley = smooth <= valley_thresh

    valleys: list[tuple[int, int, float]] = []  # (mid_y, width_px, min_density)
    i = 0
    n = len(is_valley)
    min_valley_h = max(8, int(h * 0.008))
    while i < n:
        if is_valley[i]:
            j = i
            while j < n and is_valley[j]:
                j += 1
            if (j - i) >= min_valley_h:
                mid_y = my + (i + j) // 2
                valleys.append((mid_y, j - i, float(smooth[i:j].min())))
            i = j
        else:
            i += 1

    # Choose up to (max_bands - 1) well-spaced deepest/widest valleys
    target_cuts = max_bands - 1
    min_band_h = max(int(h * 0.18), 160)
    # Exclude valleys too close to top/bottom page edge
    eligible = [v for v in valleys if min_band_h <= v[0] <= (h - min_band_h)]
    # Score valleys by width / (density + 0.005)
    eligible.sort(key=lambda v: v[1] / (v[2] + 0.005), reverse=True)

    chosen_cuts: list[int] = []
    for mid_y, _vw, _vd in eligible:
        if all(abs(mid_y - c) >= min_band_h for c in chosen_cuts):
            chosen_cuts.append(mid_y)
            if len(chosen_cuts) >= target_cuts:
                break

    # Fallback: if page is dense without clear wide valleys, split evenly into min_bands
    if len(chosen_cuts) < (min_bands - 1):
        step = h // min_bands
        chosen_cuts = [step * k for k in range(1, min_bands)]

    chosen_cuts.sort()
    boundaries = [0] + chosen_cuts + [h]
    bands: list[dict[str, int]] = []
    for idx in range(len(boundaries) - 1):
        y0 = max(0, boundaries[idx] - (overlap_px if idx > 0 else 0))
        y1 = min(h, boundaries[idx + 1] + (overlap_px if idx < len(boundaries) - 2 else 0))
        bands.append({"x": 0, "y": y0, "width": w, "height": max(1, y1 - y0)})
    return bands


def _dedupe_boundary_blocks(all_blocks: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Remove exact/near-duplicate adjacent blocks introduced by vertical band overlap."""
    deduped: list[dict[str, Any]] = []
    prev_can = ""
    for blk in all_blocks:
        can = canonicalize_latex(str(blk.get("content", "")))
        if not can:
            continue
        if can == prev_can and deduped and deduped[-1].get("kind") == blk.get("kind"):
            continue
        deduped.append(blk)
        prev_can = can
    return deduped


def run_strategy_a(
    client: IsolatedOllamaClient,
    *,
    model: str,
    sample_id: str,
    img: Image.Image,
    system_prompt: str = PROMPT_V3_SYSTEM,
    options: dict[str, Any] | None = None,
) -> dict[str, Any]:
    png = image_to_clean_png_bytes(img)
    sha = hashlib.sha256(png).hexdigest()
    try:
        resp = client.chat_ocr(
            model=model,
            image_png_bytes=png,
            system_prompt=system_prompt,
            options=options,
            schema=OCR_JSON_SCHEMA,
        )
        rec = parse_and_enrich_ocr_response(sample_id, sha, img.width, img.height, resp)
    except Exception as exc:
        rec = parse_and_enrich_ocr_response(
            sample_id, sha, img.width, img.height, {}, error=f"{type(exc).__name__}: {exc}"
        )
    rec["strategyMeta"] = {"strategy": "A_full_page", "calls": 1}
    return rec


def run_strategy_b(
    client: IsolatedOllamaClient,
    *,
    model: str,
    sample_id: str,
    img: Image.Image,
    system_prompt: str = PROMPT_V3_SYSTEM,
    options: dict[str, Any] | None = None,
    max_bands: int = 3,
) -> dict[str, Any]:
    bands = segment_page_into_bands(img, min_bands=2, max_bands=max_bands)
    full_png = image_to_clean_png_bytes(img)
    full_sha = hashlib.sha256(full_png).hexdigest()

    combined_blocks: list[dict[str, Any]] = []
    combined_uncertainties: list[dict[str, Any]] = []
    total_ms = 0
    total_prompt_tok = 0
    total_eval_tok = 0
    peak_vram: float | None = None
    peak_ram = 0.0
    band_logs: list[dict[str, Any]] = []
    any_error: str | None = None
    done_reasons: list[str] = []

    for idx, box in enumerate(bands):
        crop = img.crop((box["x"], box["y"], box["x"] + box["width"], box["y"] + box["height"]))
        crop_png = image_to_clean_png_bytes(crop)
        user_msg = (
            f"Transcribe ONLY the visible handwritten content in crop {idx + 1} of {len(bands)} "
            "(schema ordered-blocks-pixel-rect-v1). Preserve exact signs, matrices, piecewise conditions, "
            "and reading order; mark any cut-off edge symbols explicitly without inventing missing text."
        )
        try:
            resp = client.chat_ocr(
                model=model,
                image_png_bytes=crop_png,
                system_prompt=system_prompt,
                user_prompt=user_msg,
                options=options,
                schema=OCR_JSON_SCHEMA,
            )
            total_ms += int(resp.get("durationMs") or 0)
            total_prompt_tok += int(resp.get("promptEvalCount") or 0)
            total_eval_tok += int(resp.get("evalCount") or 0)
            done_reasons.append(str(resp.get("doneReason")))
            if resp.get("vramPeakMiB") is not None:
                peak_vram = resp["vramPeakMiB"] if peak_vram is None else max(peak_vram, resp["vramPeakMiB"])
            peak_ram = max(peak_ram, float(resp.get("ramPeakMiB") or 0.0))

            parsed = json.loads(resp["rawContent"])
            if not isinstance(parsed, dict) or not isinstance(parsed.get("blocks"), list):
                raise ValueError("Missing blocks list")
            block_offset = len(combined_blocks)
            for blk in parsed["blocks"]:
                combined_blocks.append({"kind": blk["kind"], "content": blk["content"]})
            for unc in parsed.get("uncertainties", []):
                adj = dict(unc)
                if isinstance(adj.get("blockIndex"), int):
                    adj["blockIndex"] = adj["blockIndex"] + block_offset
                if isinstance(adj.get("bounds"), dict):
                    b = dict(adj["bounds"])
                    b["x"] = int(b.get("x", 0)) + box["x"]
                    b["y"] = int(b.get("y", 0)) + box["y"]
                    adj["bounds"] = b
                combined_uncertainties.append(adj)
            band_logs.append({
                "band": idx + 1,
                "box": box,
                "durationMs": resp.get("durationMs"),
                "evalCount": resp.get("evalCount"),
                "blocks": len(parsed["blocks"]),
                "ok": True,
            })
        except Exception as exc:
            any_error = f"band {idx + 1}: {type(exc).__name__}"
            band_logs.append({"band": idx + 1, "box": box, "ok": False, "error": any_error})

    deduped_blocks = _dedupe_boundary_blocks(combined_blocks)
    transcript = {"blocks": deduped_blocks, "uncertainties": combined_uncertainties}
    raw_json = json.dumps(transcript, ensure_ascii=False)
    synthetic_resp = {
        "rawContent": raw_json,
        "durationMs": total_ms,
        "doneReason": "stop" if all(d == "stop" for d in done_reasons) and not any_error else ",".join(done_reasons),
        "promptEvalCount": total_prompt_tok,
        "evalCount": total_eval_tok,
        "vramPeakMiB": peak_vram,
        "ramPeakMiB": peak_ram,
        "options": options or {},
    }
    rec = parse_and_enrich_ocr_response(
        sample_id, full_sha, img.width, img.height, synthetic_resp, error=any_error if not deduped_blocks else None
    )
    rec["strategyMeta"] = {"strategy": "B_block_segmented", "calls": len(bands), "bands": band_logs}
    return rec


def _select_refinement_crops(
    img: Image.Image,
    pass1_rec: dict[str, Any],
    max_crops: int = 2,
) -> list[dict[str, Any]]:
    """Select targeted regions for Strategy C Pass-2 re-transcription based on:
    1) Explicit uncertainty pixel bounds from Pass 1 (expanded safely)
    2) Syntax/KaTeX failure, illegible blocks, or high-complexity regions (matrices/piecewise)
       mapped onto horizontal bands.
    """
    w, h = img.size
    crops: list[dict[str, Any]] = []
    transcript = pass1_rec.get("transcript") or {}
    uncertainties = transcript.get("uncertainties", [])
    blocks = transcript.get("blocks", [])

    # 1. Explicit bounds from uncertainties
    for unc in uncertainties:
        b = unc.get("bounds")
        if not isinstance(b, dict):
            continue
        bx, by = int(b.get("x", 0)), int(b.get("y", 0))
        bw, bh = int(b.get("width", 0)), int(b.get("height", 0))
        if bw < 20 or bh < 20 or bx >= w or by >= h:
            continue
        pad_x = max(40, bw // 3)
        pad_y = max(40, bh // 2)
        x0 = max(0, bx - pad_x)
        y0 = max(0, by - pad_y)
        x1 = min(w, bx + bw + pad_x)
        y1 = min(h, by + bh + pad_y)
        crops.append({
            "reason": "uncertainty_bounds",
            "blockIndex": unc.get("blockIndex"),
            "box": {"x": x0, "y": y0, "width": max(1, x1 - x0), "height": max(1, y1 - y0)},
        })
        if len(crops) >= max_crops:
            return crops

    if crops:
        return crops

    # 2. Check if Pass 1 has syntax errors, illegible blocks, or complex math (matrices/piecewise)
    norm_val = validate_latex_batch([{"id": "p1", "latex": pass1_rec.get("normalizedLatex", "")}]).get("p1", {})
    needs_band_refine = (
        not pass1_rec.get("jsonValid")
        or not norm_val.get("syntaxValid", True)
        or not norm_val.get("katexRenderClean", True)
        or pass1_rec.get("illegibleBlockCount", 0) > 0
        or pass1_rec.get("matrixCount", 0) > 0
        or pass1_rec.get("piecewiseCount", 0) > 0
    )
    if not needs_band_refine:
        return crops

    bands = segment_page_into_bands(img, min_bands=2, max_bands=3)
    # Estimate which band(s) hold complex/problematic blocks by proportional block position
    total_blocks = max(1, len(blocks))
    target_band_indices: list[int] = []
    for idx, blk in enumerate(blocks):
        content = str(blk.get("content", ""))
        is_hard = (
            blk.get("kind") == "illegible"
            or "\\begin{pmatrix" in content
            or "\\begin{bmatrix" in content
            or "\\begin{array" in content
            or "\\begin{cases" in content
            or "\\frac{" in content
        )
        if is_hard:
            bi = min(len(bands) - 1, int(idx * len(bands) / total_blocks))
            if bi not in target_band_indices:
                target_band_indices.append(bi)
    if not target_band_indices:
        # Fallback: refine the middle/bottom band where derivations/proofs typically get dense
        target_band_indices = [len(bands) - 1]

    for bi in target_band_indices:
        if len(crops) >= max_crops:
            break
        crops.append({
            "reason": "complex_or_syntax_band",
            "bandIndex": bi,
            "totalBands": len(bands),
            "box": bands[bi],
        })
    return crops


def run_strategy_c(
    client: IsolatedOllamaClient,
    *,
    model: str,
    sample_id: str,
    img: Image.Image,
    system_prompt: str = PROMPT_V3_SYSTEM,
    options: dict[str, Any] | None = None,
    pass1_cached: dict[str, Any] | None = None,
    max_refinements: int = 2,
) -> dict[str, Any]:
    """Hybrid strategy: full-page pass (A) + targeted crop refinement of difficult regions.
    Safely preserves Pass 1 blocks if a Pass 2 crop fails validation.
    """
    p1 = (
        dict(pass1_cached)
        if pass1_cached is not None
        else run_strategy_a(client, model=model, sample_id=sample_id, img=img, system_prompt=system_prompt, options=options)
    )
    crops = _select_refinement_crops(img, p1, max_crops=max_refinements)

    total_ms = int(p1.get("durationMs") or 0)
    total_prompt = int(p1.get("promptEvalCount") or 0)
    total_eval = int(p1.get("evalCount") or 0)
    peak_vram = p1.get("vramPeakMiB")
    peak_ram = float(p1.get("ramPeakMiB") or 0.0)

    p1_transcript = p1.get("transcript")
    merged_blocks = list((p1_transcript or {}).get("blocks", []))
    merged_uncertainties = list((p1_transcript or {}).get("uncertainties", []))
    refine_logs: list[dict[str, Any]] = []

    p1_syntax = validate_latex_batch([{"id": "p1", "latex": p1.get("normalizedLatex", "")}]).get("p1", {})

    for ridx, spec in enumerate(crops):
        box = spec["box"]
        crop_img = img.crop((box["x"], box["y"], box["x"] + box["width"], box["y"] + box["height"]))
        crop_png = image_to_clean_png_bytes(crop_img)
        user_msg = (
            "Focused re-transcription of a difficult region (schema ordered-blocks-pixel-rect-v1). "
            "Check every sign (+/-), subscript, superscript, fraction, matrix dimension/entry, and piecewise condition carefully. "
            "Do not invent text outside this crop; mark unreadable strokes explicitly."
        )
        try:
            resp = client.chat_ocr(
                model=model,
                image_png_bytes=crop_png,
                system_prompt=system_prompt,
                user_prompt=user_msg,
                options=options,
                schema=OCR_JSON_SCHEMA,
            )
            total_ms += int(resp.get("durationMs") or 0)
            total_prompt += int(resp.get("promptEvalCount") or 0)
            total_eval += int(resp.get("evalCount") or 0)
            if resp.get("vramPeakMiB") is not None:
                peak_vram = resp["vramPeakMiB"] if peak_vram is None else max(peak_vram, resp["vramPeakMiB"])
            peak_ram = max(peak_ram, float(resp.get("ramPeakMiB") or 0.0))

            parsed = json.loads(resp["rawContent"])
            if not isinstance(parsed, dict) or not isinstance(parsed.get("blocks"), list):
                raise ValueError("Invalid Pass 2 JSON")
            p2_norm, _ = normalize_latex_safe(parsed)
            p2_val = validate_latex_batch([{"id": "p2", "latex": p2_norm}]).get("p2", {})
            p2_valid = bool(p2_val.get("syntaxValid"))

            applied = False
            if p2_valid and parsed["blocks"]:
                # If Pass 1 failed completely, adopt Pass 2 directly
                if not merged_blocks:
                    merged_blocks = list(parsed["blocks"])
                    applied = True
                elif isinstance(spec.get("blockIndex"), int) and 0 <= spec["blockIndex"] < len(merged_blocks):
                    b_idx = spec["blockIndex"]
                    # Replace the targeted uncertain block if Pass 2 produced cleaner non-empty content
                    merged_blocks[b_idx : b_idx + 1] = list(parsed["blocks"])
                    applied = True
                elif not p1_syntax.get("syntaxValid", True) and "bandIndex" in spec:
                    # Replace proportional band slice when Pass 1 had syntax errors
                    tb = max(1, int(spec["totalBands"]))
                    bi = int(spec["bandIndex"])
                    start_i = int(bi * len(merged_blocks) / tb)
                    end_i = int((bi + 1) * len(merged_blocks) / tb)
                    if end_i > start_i:
                        merged_blocks[start_i:end_i] = list(parsed["blocks"])
                        applied = True
                elif "bandIndex" in spec and p2_val.get("katexRenderClean"):
                    # Keep Pass 1 when already syntax-clean, unless Pass 2 recovered additional matrices/piecewise
                    p1_mats = len(extract_matrices(p1.get("normalizedLatex", "")))
                    p2_mats = len(extract_matrices(p2_norm))
                    p1_pw = len(extract_piecewise_conditions(p1.get("normalizedLatex", "")))
                    p2_pw = len(extract_piecewise_conditions(p2_norm))
                    if (p2_mats > p1_mats) or (p2_pw > p1_pw):
                        tb = max(1, int(spec["totalBands"]))
                        bi = int(spec["bandIndex"])
                        start_i = int(bi * len(merged_blocks) / tb)
                        end_i = int((bi + 1) * len(merged_blocks) / tb)
                        if end_i > start_i:
                            merged_blocks[start_i:end_i] = list(parsed["blocks"])
                            applied = True

            # Record any newly localized uncertainties from Pass 2 (mapped back to page coordinates)
            for unc in parsed.get("uncertainties", []):
                adj = dict(unc)
                if isinstance(adj.get("bounds"), dict):
                    b = dict(adj["bounds"])
                    b["x"] = int(b.get("x", 0)) + box["x"]
                    b["y"] = int(b.get("y", 0)) + box["y"]
                    adj["bounds"] = b
                if adj.get("label") and not any(u.get("label") == adj["label"] for u in merged_uncertainties):
                    merged_uncertainties.append(adj)

            refine_logs.append({
                "refinement": ridx + 1,
                "reason": spec["reason"],
                "box": box,
                "durationMs": resp.get("durationMs"),
                "p2SyntaxValid": p2_valid,
                "applied": applied,
            })
        except Exception as exc:
            refine_logs.append({
                "refinement": ridx + 1,
                "reason": spec["reason"],
                "box": box,
                "applied": False,
                "error": f"{type(exc).__name__}",
            })

    deduped = _dedupe_boundary_blocks(merged_blocks)
    merged_transcript = {"blocks": deduped, "uncertainties": merged_uncertainties}
    full_sha = p1["imageSha256"]
    synthetic_resp = {
        "rawContent": json.dumps(merged_transcript, ensure_ascii=False),
        "durationMs": total_ms,
        "doneReason": p1.get("doneReason"),
        "promptEvalCount": total_prompt,
        "evalCount": total_eval,
        "vramPeakMiB": peak_vram,
        "ramPeakMiB": peak_ram,
        "options": p1.get("options") or options or {},
    }
    rec = parse_and_enrich_ocr_response(sample_id, full_sha, img.width, img.height, synthetic_resp)
    rec["strategyMeta"] = {
        "strategy": "C_hybrid_refine",
        "calls": 1 + len(crops),
        "refinements": refine_logs,
    }
    return rec
