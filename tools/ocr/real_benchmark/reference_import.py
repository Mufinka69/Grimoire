"""Import and validate independent reference transcriptions from private_ocr_dataset/reference/.

Security & scientific integrity invariants:
- NEVER accepts Qwen3-VL / Ollama outputs as reference ground truth.
- Verifies SHA-256 binding against the local dataset manifest.
- Requires explicit owner verification (`ownerVerified: true`) before real OCR
  accuracy can be declared.
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

FORBIDDEN_GROUND_TRUTH_MARKERS = (
    "qwen", "ollama", "local-ocr-draft", "cloud-ocr", "claude-", "gemini-",
    "claude sonnet", "claude opus", "gemini 4", "gemini 3",
)


class ReferenceImportError(ValueError):
    """Raised when an imported reference transcription fails integrity checks."""


def _assert_not_model_generated(meta: dict[str, Any], path_label: str) -> None:
    fields = [
        str(meta.get("source", "")),
        str(meta.get("author", "")),
        str(meta.get("annotator", "")),
        str(meta.get("generator", "")),
        str(meta.get("model", "")),
    ]
    joined = " ".join(fields).lower()
    if re.search(r"\bgpt[- ]?\d", joined):
        raise ReferenceImportError(f"Refusing reference '{path_label}': model-generated GPT reference.")
    for marker in FORBIDDEN_GROUND_TRUTH_MARKERS:
        if marker in joined:
            raise ReferenceImportError(
                f"Refusing reference '{path_label}': model-generated marker '{marker}' "
                "cannot be used as ground truth."
            )


def _normalize_reference_entry(
    raw: dict[str, Any],
    manifest_by_id: dict[str, dict[str, Any]],
    label: str,
) -> dict[str, Any]:
    _assert_not_model_generated(raw, label)
    item_id = raw.get("id")
    if not isinstance(item_id, str) or item_id not in manifest_by_id:
        raise ReferenceImportError(f"Unknown or missing sample id in '{label}': {item_id!r}")

    manifest_item = manifest_by_id[item_id]
    ref_sha = raw.get("sourceSha256")
    if ref_sha is not None and ref_sha != manifest_item["sha256"]:
        raise ReferenceImportError(
            f"SHA-256 mismatch for '{item_id}' in '{label}': expected {manifest_item['sha256'][:12]}, "
            f"got {str(ref_sha)[:12]}"
        )

    latex = raw.get("latex")
    blocks = raw.get("blocks")
    if not isinstance(latex, str) or not latex.strip():
        if isinstance(blocks, list) and blocks:
            parts = []
            for blk in blocks:
                kind = blk.get("kind")
                content = str(blk.get("content", "")).strip()
                if kind == "math":
                    parts.append(f"\\[\n{content}\n\\]")
                elif kind == "illegible":
                    parts.append(f"% [nieczytelne: {content}]")
                else:
                    parts.append(content)
            latex = "\n\n".join(parts)
        else:
            raise ReferenceImportError(f"Reference '{label}' has empty latex and no blocks.")

    return {
        "id": item_id,
        "split": manifest_item["split"],
        "sourceSha256": manifest_item["sha256"],
        "sha256Verified": ref_sha == manifest_item["sha256"],
        "annotator": str(raw.get("annotator") or raw.get("author") or "external-reviewer"),
        "ownerVerified": raw.get("ownerVerified") is True,
        "latex": latex,
        "blocks": blocks if isinstance(blocks, list) else None,
        "illegibleSpans": raw.get("illegibleSpans", []),
        "authorErrors": raw.get("authorErrors", []),
        "notes": raw.get("notes", ""),
    }


def load_references(dataset_root: Path, split: str | None = None) -> dict[str, Any]:
    """Load and validate independent reference transcriptions from dataset_root/reference/.

    Supported layouts inside `private_ocr_dataset/reference/`:
    1. Unified JSON: `references.json` with `{"items": [ ... ]}`
    2. Per-page JSON: `<id>.json` (e.g. `page-01.json`)
    3. Per-page `.tex` + `<id>.meta.json` sidecar (`{"sourceSha256": ..., "annotator": ..., "ownerVerified": true}`)
    """
    manifest_path = dataset_root / "manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    manifest_by_id = {item["id"]: item for item in manifest["items"]}
    selected_ids = {item_id for item_id, item in manifest_by_id.items()
                    if split is None or item["split"] == split}

    ref_dir = dataset_root / "reference"
    loaded: dict[str, dict[str, Any]] = {}
    errors: list[str] = []

    if ref_dir.is_dir():
        unified = ref_dir / "references.json"
        if unified.is_file():
            try:
                doc = json.loads(unified.read_text(encoding="utf-8"))
                _assert_not_model_generated(doc if isinstance(doc, dict) else {}, unified.name)
                for entry in doc.get("items", []):
                    if entry.get("id") in manifest_by_id and entry["id"] not in selected_ids:
                        continue
                    norm = _normalize_reference_entry(entry, manifest_by_id, unified.name)
                    loaded[norm["id"]] = norm
            except Exception as exc:
                errors.append(str(exc))

        for json_file in sorted(ref_dir.glob("*.json")):
            if json_file.name in ("references.json", "SCHEMA.json") or json_file.name.endswith(".meta.json"):
                continue
            if json_file.stem in manifest_by_id and json_file.stem not in selected_ids:
                continue
            try:
                entry = json.loads(json_file.read_text(encoding="utf-8"))
                if "id" not in entry:
                    entry["id"] = json_file.stem
                if entry["id"] in manifest_by_id and entry["id"] not in selected_ids:
                    continue
                norm = _normalize_reference_entry(entry, manifest_by_id, json_file.name)
                loaded[norm["id"]] = norm
            except Exception as exc:
                errors.append(str(exc))

        for tex_file in sorted(ref_dir.glob("*.tex")):
            item_id = tex_file.stem
            if item_id in loaded or item_id not in selected_ids:
                continue
            meta_file = ref_dir / f"{item_id}.meta.json"
            if not meta_file.is_file():
                errors.append(f"Missing required sidecar metadata for '{tex_file.name}': {meta_file.name}")
                continue
            try:
                meta = json.loads(meta_file.read_text(encoding="utf-8"))
                meta["id"] = item_id
                meta["latex"] = tex_file.read_text(encoding="utf-8")
                norm = _normalize_reference_entry(meta, manifest_by_id, tex_file.name)
                loaded[norm["id"]] = norm
            except Exception as exc:
                errors.append(str(exc))

    total = len(selected_ids)
    verified_count = sum(1 for r in loaded.values() if r["ownerVerified"] and r["sha256Verified"])
    if not loaded:
        status = "reference_pending"
    elif errors or verified_count < len(loaded):
        status = "reference_unverified"
    else:
        status = "reference_ready"

    return {
        "status": status,
        "canDeclareAccuracy": status == "reference_ready" and verified_count > 0,
        "manifestItems": total,
        "loadedCount": len(loaded),
        "ownerVerifiedCount": verified_count,
        "errors": errors,
        "references": loaded,
    }


REFERENCE_SCHEMA_EXAMPLE = {
    "_comment": "Template for independent reference transcription verified by the owner. Place <id>.json or references.json in private_ocr_dataset/reference/.",
    "id": "page-01",
    "sourceSha256": "<exact 64-hex sha256 from private_ocr_dataset/manifest.json>",
    "annotator": "chatgpt-external-reviewer",
    "ownerVerified": True,
    "latex": "Treść tekstowa...\n\n\\[\nA^{+} = (A^{T} A)^{-1} A^{T}\n\\]",
    "blocks": [
        {"kind": "text", "content": "Treść tekstowa..."},
        {"kind": "math", "content": "A^{+} = (A^{T} A)^{-1} A^{T}"},
    ],
    "illegibleSpans": [],
    "authorErrors": [],
    "notes": "",
}
