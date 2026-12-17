"""Image preprocessing variants for real handwritten math notes (Section 5).

Safety & mathematical fidelity invariants:
- Original images are NEVER modified; every variant is saved separately.
- Never applies destructive hard binarization that erases thin fraction bars,
  minus signs, dots, subscripts, or superscripts.
- All geometric transforms fail safe (no-op) when detection confidence is low.
"""

from __future__ import annotations

import io
import json
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image, ImageFilter, ImageOps

from .runner import IsolatedOllamaClient, image_to_clean_png_bytes


# ---------------------------------------------------------------------------
# 1. Orientation detection (geometric + optional local isolated Ollama check)
# ---------------------------------------------------------------------------

def detect_90_orientation_geometric(img: Image.Image) -> int:
    """Fast pure-numpy heuristic: returns 90 if page appears rotated sideways, else 0."""
    gray = np.asarray(img.convert("L"), dtype=np.float32)
    thresh = float(gray.mean()) - 0.8 * float(gray.std())
    ink = (gray < thresh).astype(np.float32)
    row_var = float(ink.mean(axis=1).var())
    col_var = float(ink.mean(axis=0).var())
    ratio = row_var / (col_var + 1e-9)
    if img.width > img.height or ratio < 0.25:
        return 90
    return 0


UPRIGHT_SCHEMA: dict[str, Any] = {
    "type": "object",
    "required": ["is_upright_readable", "confidence"],
    "additionalProperties": False,
    "properties": {
        "is_upright_readable": {"type": "boolean"},
        "confidence": {"type": "string", "enum": ["high", "medium", "low"]},
    },
}


def _check_upright_local_ollama(
    client: IsolatedOllamaClient,
    model: str,
    img: Image.Image,
) -> tuple[bool, str]:
    thumb = img.convert("RGB").copy()
    thumb.thumbnail((512, 512), Image.Resampling.LANCZOS)
    png = image_to_clean_png_bytes(thumb)
    resp = client.chat_ocr(
        model=model,
        image_png_bytes=png,
        system_prompt=(
            "Look at this handwritten page image. Are the lines of text/math currently HORIZONTAL "
            "and RIGHT-SIDE UP (readable normally left-to-right, top-to-bottom without tilting your head)? "
            "Return ONLY JSON: {\"is_upright_readable\": true|false, \"confidence\": \"high\"|\"medium\"|\"low\"}."
        ),
        user_prompt="Is this image upright and horizontal right now?",
        options={"num_ctx": 2048, "num_predict": 48, "temperature": 0.0, "repeat_penalty": 1.0},
        schema=UPRIGHT_SCHEMA,
        timeout=60,
    )
    parsed = json.loads(resp["rawContent"])
    return bool(parsed["is_upright_readable"]), str(parsed["confidence"])


def detect_orientation_local_ollama(
    client: IsolatedOllamaClient,
    model: str,
    img: Image.Image,
) -> tuple[int, str]:
    """Consensus geometric + uprightness-verification orientation detector.

    Avoids false-positive 90-degree rotations on portrait pages by testing
    explicitly rotated thumbnails for upright readability:
    - Landscape pages (`w > h`) test 90° vs 270° first (then 0°/180° fallback).
    - Portrait pages (`h >= w`) test 0° first, then 180° (only testing 90°/270°
      if neither 0° nor 180° is upright).
    """
    candidates = [90, 270, 0, 180] if img.width > img.height else [0, 180, 90, 270]
    rank = {"high": 3, "medium": 2, "low": 1}
    best_deg = 0
    best_conf = "low"
    best_score = -1

    for deg in candidates:
        cand_img = rotate_cw(img, deg)
        ok, conf = _check_upright_local_ollama(client, model, cand_img)
        if ok:
            score = rank.get(conf, 1)
            if score > best_score:
                best_deg, best_conf, best_score = deg, conf, score
            if conf == "high":
                return deg, conf

    if best_score > 0:
        return best_deg, best_conf
    # Safe fallback: geometric 90° if landscape, else 0°
    return (90 if img.width > img.height else 0), "low"


def rotate_cw(img: Image.Image, degrees_cw: int) -> Image.Image:
    deg = degrees_cw % 360
    if deg == 0:
        return img.copy()
    if deg == 90:
        return img.transpose(Image.Transpose.ROTATE_270)
    if deg == 180:
        return img.transpose(Image.Transpose.ROTATE_180)
    if deg == 270:
        return img.transpose(Image.Transpose.ROTATE_90)
    return img.rotate(-deg, resample=Image.Resampling.BICUBIC, expand=True)


# ---------------------------------------------------------------------------
# 2. Gentle illumination normalization (preserves thin strokes)
# ---------------------------------------------------------------------------

def normalize_illumination(img: Image.Image, target_bg: float = 236.0, strength: float = 0.88) -> Image.Image:
    """Remove uneven lighting and shadows by dividing luminance by a smooth
    large-scale background estimate, keeping continuous tone so thin minus
    signs, dots, fraction bars, and faint pencil strokes are never erased.
    """
    rgb = img.convert("RGB")
    w, h = rgb.size
    arr = np.asarray(rgb, dtype=np.float32)

    # Estimate smooth paper illumination on downscaled image using morphological-like
    # percentile/max-filter approximation (rank filter) + heavy Gaussian blur so ink
    # never pulls down the background estimate.
    scale = max(1, min(w, h) // 128)
    sw, sh = max(16, w // scale), max(16, h // scale)
    small = rgb.resize((sw, sh), Image.Resampling.BILINEAR)
    # MaxFilter(9) lifts ink strokes out of the background field; GaussianBlur smooths it
    bg_small = small.filter(ImageFilter.MaxFilter(size=9)).filter(ImageFilter.GaussianBlur(radius=8))
    bg_full = bg_small.resize((w, h), Image.Resampling.BILINEAR)
    bg = np.asarray(bg_full, dtype=np.float32)

    # Smooth division per channel with safe floor
    corrected = (arr / np.maximum(bg, 30.0)) * target_bg
    blended = arr * (1.0 - strength) + corrected * strength
    out = np.clip(blended, 0.0, 255.0).astype(np.uint8)
    return Image.fromarray(out, mode="RGB")


# ---------------------------------------------------------------------------
# 3. Gentle local contrast enhancement (stroke-preserving soft stretch)
# ---------------------------------------------------------------------------

def enhance_local_contrast(img: Image.Image, gamma_ink: float = 0.82) -> Image.Image:
    """Gentle continuous-tone contrast enhancement that darkens faint ink strokes
    without thresholding or amplifying empty paper grain.
    """
    rgb = img.convert("RGB")
    arr = np.asarray(rgb, dtype=np.float32)
    gray = 0.299 * arr[:, :, 0] + 0.587 * arr[:, :, 1] + 0.114 * arr[:, :, 2]

    # Global soft percentile bounds (preserve extreme ink & bright paper)
    p_low = float(np.percentile(gray, 1.0))
    p_high = float(np.percentile(gray, 96.0))
    span = max(35.0, p_high - p_low)

    norm = np.clip((arr - p_low) / span, 0.0, 1.0)
    # Apply gentle S-like gamma darkening to strokes below 0.88 while keeping paper clean
    ink_boost = np.where(norm < 0.88, np.power(norm / 0.88, 1.0 / gamma_ink) * 0.88, norm)
    out = np.clip(ink_boost * 255.0, 0.0, 255.0).astype(np.uint8)
    return Image.fromarray(out, mode="RGB")


# ---------------------------------------------------------------------------
# 4. Conservative dark-border / margin auto-crop (never clips ink)
# ---------------------------------------------------------------------------

def crop_page_margins(img: Image.Image, safety_pad_ratio: float = 0.03) -> tuple[Image.Image, dict[str, int]]:
    """Trim outer dark desk background or wide empty borders while preserving
    a generous safety margin around all detected paper/ink content.
    """
    rgb = img.convert("RGB")
    w, h = rgb.size
    gray = np.asarray(rgb.convert("L"), dtype=np.float32)

    # Identify bright paper region vs dark desk border around outer perimeter
    border_vals = np.concatenate([gray[0, :], gray[-1, :], gray[:, 0], gray[:, -1]])
    center_med = float(np.median(gray[h // 4 : 3 * h // 4, w // 4 : 3 * w // 4]))
    border_med = float(np.median(border_vals))

    x0, y0, x1, y1 = 0, 0, w, h
    # Only trim dark desk border if edges are noticeably darker than paper center
    if center_med - border_med > 22.0:
        paper_thresh = border_med + 0.45 * (center_med - border_med)
        paper_mask = gray > paper_thresh
        row_cov = paper_mask.mean(axis=1)
        col_cov = paper_mask.mean(axis=0)
        ys = np.where(row_cov > 0.25)[0]
        xs = np.where(col_cov > 0.25)[0]
        if len(ys) > h * 0.5 and len(xs) > w * 0.5:
            pad_x = max(16, int(w * safety_pad_ratio))
            pad_y = max(16, int(h * safety_pad_ratio))
            x0 = max(0, int(xs[0]) - pad_x)
            y0 = max(0, int(ys[0]) - pad_y)
            x1 = min(w, int(xs[-1]) + 1 + pad_x)
            y1 = min(h, int(ys[-1]) + 1 + pad_y)

    # Never crop away more than 25% of width or height conservatively
    if (x1 - x0) < int(w * 0.75) or (y1 - y0) < int(h * 0.75):
        x0, y0, x1, y1 = 0, 0, w, h

    cropped = rgb.crop((x0, y0, x1, y1))
    return cropped, {"x": x0, "y": y0, "width": x1 - x0, "height": y1 - y0}


# ---------------------------------------------------------------------------
# 5. Safe perspective rectification (only when clear paper quad exists)
# ---------------------------------------------------------------------------

def _solve_perspective_coeffs(
    src_pts: list[tuple[float, float]], dst_pts: list[tuple[float, float]]
) -> list[float]:
    """Solve PIL Perspective transform mapping dst -> src (8 coefficients)."""
    matrix = []
    rhs = []
    for (sx, sy), (dx, dy) in zip(src_pts, dst_pts):
        matrix.append([dx, dy, 1.0, 0.0, 0.0, 0.0, -sx * dx, -sx * dy])
        matrix.append([0.0, 0.0, 0.0, dx, dy, 1.0, -sy * dx, -sy * dy])
        rhs.extend([sx, sy])
    A = np.asarray(matrix, dtype=np.float64)
    b = np.asarray(rhs, dtype=np.float64)
    res, _, _, _ = np.linalg.lstsq(A, b, rcond=None)
    return [float(v) for v in res]


def correct_perspective(img: Image.Image) -> tuple[Image.Image, bool]:
    """Detect outer paper quadrilateral against darker background and apply
    gentle perspective rectification. Returns (image, applied_bool).
    Fails safe (no-op) if paper fills the frame or corners are ambiguous.
    """
    rgb = img.convert("RGB")
    w, h = rgb.size
    gray = np.asarray(rgb.convert("L"), dtype=np.float32)

    center_med = float(np.median(gray[h // 4 : 3 * h // 4, w // 4 : 3 * w // 4]))
    border_med = float(np.median(np.concatenate([gray[0, :], gray[-1, :], gray[:, 0], gray[:, -1]])))
    if center_med - border_med < 25.0:
        return rgb, False

    thresh = border_med + 0.5 * (center_med - border_med)
    mask = gray > thresh

    # Find left/right edges on sampled rows (20%..80% height)
    ys_sample = np.linspace(int(h * 0.15), int(h * 0.85), 25, dtype=int)
    left_pts, right_pts = [], []
    for y in ys_sample:
        xs = np.where(mask[y])[0]
        if len(xs) > w * 0.5:
            left_pts.append((float(xs[0]), float(y)))
            right_pts.append((float(xs[-1]), float(y)))
    if len(left_pts) < 10 or len(right_pts) < 10:
        return rgb, False

    # Fit lines x = a*y + b for left and right edges
    ly = np.array([p[1] for p in left_pts])
    lx = np.array([p[0] for p in left_pts])
    ry = np.array([p[1] for p in right_pts])
    rx = np.array([p[0] for p in right_pts])
    la, lb = np.polyfit(ly, lx, 1)
    ra, rb = np.polyfit(ry, rx, 1)

    tl = (max(0.0, min(w * 0.2, la * 0 + lb)), 0.0)
    bl = (max(0.0, min(w * 0.2, la * (h - 1) + lb)), float(h - 1))
    tr = (min(float(w - 1), max(w * 0.8, ra * 0 + rb)), 0.0)
    br = (min(float(w - 1), max(w * 0.8, ra * (h - 1) + rb)), float(h - 1))

    # Only apply if perspective trapezoid tilt is significant (>1.5% width) and safe (<18% width)
    shift = max(abs(tl[0] - bl[0]), abs(tr[0] - br[0]))
    if shift < w * 0.015 or shift > w * 0.18:
        return rgb, False

    dst = [(0.0, 0.0), (float(w - 1), 0.0), (float(w - 1), float(h - 1)), (0.0, float(h - 1))]
    src = [tl, tr, br, bl]
    coeffs = _solve_perspective_coeffs(src, dst)
    warped = rgb.transform((w, h), Image.Transform.PERSPECTIVE, coeffs, resample=Image.Resampling.BICUBIC)
    return warped, True


# ---------------------------------------------------------------------------
# 6. Fine deskew & gentle page-curvature baseline straightening
# ---------------------------------------------------------------------------

def correct_skew_and_curve(img: Image.Image, max_angle_deg: float = 5.0) -> tuple[Image.Image, dict[str, Any]]:
    """Measure small residual page skew ([-5°, +5°]) via ink horizontal-projection
    variance and apply gentle deskew + bounded smooth vertical baseline flattening.
    """
    rgb = img.convert("RGB")
    w, h = rgb.size
    # Work on downscaled grayscale for fast skew search
    small_w = min(480, w)
    small_h = max(64, int(h * small_w / w))
    small = rgb.convert("L").resize((small_w, small_h), Image.Resampling.BILINEAR)
    arr = np.asarray(small, dtype=np.float32)
    thresh = float(arr.mean()) - 0.75 * float(arr.std())
    ink_img = Image.fromarray(((arr < thresh) * 255).astype(np.uint8), mode="L")

    best_angle = 0.0
    best_score = -1.0
    for deg in np.linspace(-max_angle_deg, max_angle_deg, 21):
        rot = ink_img.rotate(float(deg), resample=Image.Resampling.BILINEAR, fillcolor=0)
        proj = np.asarray(rot, dtype=np.float32).mean(axis=1)
        score = float(proj.var())
        if score > best_score:
            best_score = score
            best_angle = float(deg)

    # Apply deskew only if angle >= 0.5 deg
    deskewed = rgb
    applied_angle = 0.0
    if abs(best_angle) >= 0.5:
        bg_fill = tuple(int(c) for c in np.median(np.asarray(rgb, dtype=np.float32).reshape(-1, 3), axis=0))
        deskewed = rgb.rotate(best_angle, resample=Image.Resampling.BICUBIC, fillcolor=bg_fill)
        applied_angle = round(best_angle, 2)

    # Gentle page-curvature check: compare vertical ink profile across 5 columns
    g2 = np.asarray(deskewed.convert("L"), dtype=np.float32)
    ink2 = (g2 < (float(g2.mean()) - 0.8 * float(g2.std()))).astype(np.float32)
    n_strips = 5
    strip_w = w // n_strips
    max_shift = max(4, int(h * 0.02))
    center_prof = ink2[:, 2 * strip_w : 3 * strip_w].mean(axis=1)
    center_prof = center_prof - center_prof.mean()
    shifts = [0.0] * n_strips
    confs = []
    for k in range(n_strips):
        if k == 2:
            continue
        prof = ink2[:, k * strip_w : (k + 1) * strip_w].mean(axis=1)
        prof = prof - prof.mean()
        denom = float(np.linalg.norm(center_prof) * np.linalg.norm(prof)) + 1e-9
        best_s, best_c = 0, -1.0
        for s in range(-max_shift, max_shift + 1):
            if s == 0:
                c = float(np.dot(center_prof, prof)) / denom
            elif s > 0:
                c = float(np.dot(center_prof[s:], prof[:-s])) / denom
            else:
                c = float(np.dot(center_prof[:s], prof[-s:])) / denom
            if c > best_c:
                best_c, best_s = c, s
        shifts[k] = float(best_s)
        confs.append(best_c)

    # Apply smooth quadratic vertical warp ONLY if strong correlation and noticeable curve
    curve_applied = False
    if confs and min(confs) > 0.45 and max(abs(s) for s in shifts) >= 4.0:
        xs_centers = np.array([(k + 0.5) * strip_w for k in range(n_strips)], dtype=np.float64)
        poly = np.polyfit(xs_centers, np.array(shifts, dtype=np.float64), 2)
        col_x = np.arange(w, dtype=np.float64)
        dy = np.clip(np.polyval(poly, col_x), -max_shift, max_shift)
        arr_full = np.asarray(deskewed, dtype=np.float32)
        out_arr = np.empty_like(arr_full)
        row_y = np.arange(h, dtype=np.float64)
        for x in range(w):
            src_y = np.clip(row_y - dy[x], 0.0, h - 1.0)
            y0 = np.floor(src_y).astype(int)
            y1 = np.minimum(y0 + 1, h - 1)
            frac = (src_y - y0)[:, None]
            out_arr[:, x, :] = arr_full[y0, x, :] * (1.0 - frac) + arr_full[y1, x, :] * frac
        deskewed = Image.fromarray(np.clip(out_arr, 0, 255).astype(np.uint8), mode="RGB")
        curve_applied = True

    return deskewed, {"skewAngleDeg": applied_angle, "curveApplied": curve_applied, "stripShifts": shifts}


# ---------------------------------------------------------------------------
# 7. Stroke-preserving edge-aware denoising (bilateral-style 3x3)
# ---------------------------------------------------------------------------

def denoise_edge_preserving(img: Image.Image, sigma_r: float = 18.0) -> Image.Image:
    """Gentle 3x3 range-weighted (bilateral) filter in pure numpy.
    Smooths paper noise and JPEG/WebP block artifacts while preserving sharp
    1-2px minus signs, dots, fraction bars, and subscripts.
    """
    arr = np.asarray(img.convert("RGB"), dtype=np.float32)
    padded = np.pad(arr, ((1, 1), (1, 1), (0, 0)), mode="edge")
    center = arr
    num = np.zeros_like(arr)
    den = np.zeros((arr.shape[0], arr.shape[1], 1), dtype=np.float32)
    inv_2s2 = 1.0 / (2.0 * sigma_r * sigma_r)
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            spatial_w = 1.0 if (dx == 0 and dy == 0) else (0.5 if dx == 0 or dy == 0 else 0.25)
            neigh = padded[1 + dy : 1 + dy + arr.shape[0], 1 + dx : 1 + dx + arr.shape[1], :]
            diff2 = np.mean((neigh - center) ** 2, axis=2, keepdims=True)
            w_pix = spatial_w * np.exp(-diff2 * inv_2s2)
            num += neigh * w_pix
            den += w_pix
    out = np.clip(num / np.maximum(den, 1e-6), 0.0, 255.0).astype(np.uint8)
    return Image.fromarray(out, mode="RGB")


# ---------------------------------------------------------------------------
# 8. Resolution scaling variants
# ---------------------------------------------------------------------------

def scale_resolution(img: Image.Image, factor: float, subtle_sharpen: bool = False) -> Image.Image:
    if abs(factor - 1.0) < 1e-3:
        return img.copy()
    w, h = img.size
    nw = max(64, int(round(w * factor)))
    nh = max(64, int(round(h * factor)))
    resample = Image.Resampling.BICUBIC if factor > 1.0 else Image.Resampling.LANCZOS
    out = img.resize((nw, nh), resample=resample)
    if subtle_sharpen and factor > 1.0:
        out = out.filter(ImageFilter.UnsharpMask(radius=1.0, percent=70, threshold=4))
    return out


# ---------------------------------------------------------------------------
# Named preprocessing pipelines (saved separately for every variant)
# ---------------------------------------------------------------------------

VARIANT_NAMES = (
    "v1_orient",
    "v2_orient_illum",
    "v3_orient_illum_contrast",
    "v4_orient_illum_crop_persp",
    "v5_orient_illum_skew_curve",
    "v6_orient_illum_denoise",
    "v7_orient_illum_res125",
    "v8_orient_illum_res075",
)


def apply_variant(
    raw_img: Image.Image,
    variant: str,
    orientation_cw: int = 0,
) -> tuple[Image.Image, dict[str, Any]]:
    base = ImageOps.exif_transpose(raw_img).convert("RGB")
    oriented = rotate_cw(base, orientation_cw)
    meta: dict[str, Any] = {"orientationCw": orientation_cw, "variant": variant}

    if variant == "v0_raw_png":
        return base, {"orientationCw": 0, "variant": variant}
    if variant == "v1_orient":
        return oriented, meta
    if variant == "v2_orient_illum":
        return normalize_illumination(oriented), meta
    if variant == "v3_orient_illum_contrast":
        return enhance_local_contrast(normalize_illumination(oriented)), meta
    if variant == "v4_orient_illum_crop_persp":
        persp, persp_applied = correct_perspective(oriented)
        cropped, crop_box = crop_page_margins(persp)
        meta["perspectiveApplied"] = persp_applied
        meta["cropBox"] = crop_box
        return normalize_illumination(cropped), meta
    if variant == "v5_orient_illum_skew_curve":
        illum = normalize_illumination(oriented)
        rect, skew_meta = correct_skew_and_curve(illum)
        meta.update(skew_meta)
        return rect, meta
    if variant == "v6_orient_illum_denoise":
        illum = normalize_illumination(oriented)
        return denoise_edge_preserving(illum, sigma_r=18.0), meta
    if variant == "v7_orient_illum_res125":
        illum = normalize_illumination(oriented)
        return scale_resolution(illum, 1.25, subtle_sharpen=True), meta
    if variant == "v8_orient_illum_res075":
        illum = normalize_illumination(oriented)
        return scale_resolution(illum, 0.75, subtle_sharpen=False), meta
    raise ValueError(f"Unknown preprocessing variant: {variant}")
