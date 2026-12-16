"""Reproducible CLI for the v10.2 real handwritten math notes OCR benchmark.

Usage:
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli init-manifest
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli baseline
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli eval-refs --run private_ocr_dataset/runs/<run>.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any

from .dataset import build_manifest, verify_originals_intact
from .metrics import score_pair
from .reference_import import REFERENCE_SCHEMA_EXAMPLE, load_references
from .runner import (
    DEFAULT_MODEL,
    PROMPT_V2_SYSTEM,
    PROMPT_V2_VERSION,
    finalize_run_artifact,
    isolated_ollama_session,
    load_image_as_clean_png_bytes,
    parse_and_enrich_ocr_response,
)

DEFAULT_DATASET = Path("private_ocr_dataset")


def cmd_init_manifest(args: argparse.Namespace) -> None:
    root = Path(args.dataset)
    m = build_manifest(root)
    ref_schema = root / "reference" / "SCHEMA.json"
    ref_schema.write_text(json.dumps(REFERENCE_SCHEMA_EXAMPLE, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    ok, errs = verify_originals_intact(root)
    print(json.dumps({
        "splits": m["splits"],
        "originalsIntact": ok,
        "errors": errs,
        "itemCount": len(m["items"]),
    }, indent=2))


def cmd_baseline(args: argparse.Namespace) -> None:
    root = Path(args.dataset)
    manifest = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
    split_name = args.split
    if split_name == "final" and not args.allow_final:
        raise SystemExit("Refusing to touch 'final' holdout split without explicit --allow-final!")
    items = [x for x in manifest["items"] if x["split"] == split_name]

    with isolated_ollama_session() as client:
        model_info = client.verify_model(args.model)
        print("VERIFIED MODEL:", json.dumps(model_info), flush=True)
        results: list[dict[str, Any]] = []
        for item in items:
            img_path = root / "images" / item["filename"]
            png_bytes, w, h = load_image_as_clean_png_bytes(img_path)
            png_sha = hashlib.sha256(png_bytes).hexdigest()
            try:
                resp = client.chat_ocr(
                    model=args.model,
                    image_png_bytes=png_bytes,
                    system_prompt=PROMPT_V2_SYSTEM,
                )
                rec = parse_and_enrich_ocr_response(item["id"], png_sha, w, h, resp)
            except Exception as exc:
                rec = parse_and_enrich_ocr_response(
                    item["id"], png_sha, w, h, {}, error=f"{type(exc).__name__}: {exc}"
                )
            print(
                f"[baseline] {rec['id']}: {rec['durationMs']}ms done={rec['doneReason']} "
                f"json={rec['jsonValid']} tok={rec['promptEvalCount']}/{rec['evalCount']} "
                f"blk={rec['blockCount']} mat={rec['matrixCount']} pw={rec['piecewiseCount']} "
                f"vram={rec['vramPeakMiB']}MiB ram={rec['ramPeakMiB']}MiB",
                flush=True,
            )
            results.append(rec)

    out_path = root / "runs" / f"baseline_v10_2_{split_name}.json"
    safe_report = finalize_run_artifact(
        run_label=f"baseline_v10_2_{split_name}",
        split=split_name,
        model_info=model_info,
        prompt_version=PROMPT_V2_VERSION,
        strategy="A_full_page_baseline",
        variant="v0_raw_png",
        items=results,
        out_path=out_path,
    )
    print(json.dumps(safe_report, indent=2))


def cmd_eval_refs(args: argparse.Namespace) -> None:
    root = Path(args.dataset)
    refs_info = load_references(root)
    if not refs_info["canDeclareAccuracy"]:
        print(json.dumps({
            "status": refs_info["status"],
            "canDeclareAccuracy": False,
            "loadedCount": refs_info["loadedCount"],
            "ownerVerifiedCount": refs_info["ownerVerifiedCount"],
            "errors": refs_info["errors"],
            "message": "Approved independent reference transcriptions are not yet available; refusing to declare real OCR accuracy.",
        }, indent=2))
        return

    run_data = json.loads(Path(args.run).read_text(encoding="utf-8"))
    refs = refs_info["references"]
    per_page = []
    for item in run_data.get("results", []):
        ref = refs.get(item["id"])
        if not ref or not ref["ownerVerified"]:
            continue
        scored = score_pair(
            ref["latex"],
            item.get("normalizedLatex") or item.get("rawLatex") or "",
            ref_blocks=ref.get("blocks"),
            hyp_transcript=item.get("transcript"),
            ref_illegible_count=len(ref.get("illegibleSpans") or []) or None,
            syntax_info=item.get("normSyntax"),
        )
        per_page.append({"id": item["id"], "split": ref["split"], "metrics": scored})

    print(json.dumps({
        "status": "reference_ready",
        "canDeclareAccuracy": True,
        "runLabel": run_data.get("runLabel"),
        "evaluatedPages": len(per_page),
        "perPage": per_page,
    }, indent=2))


def main() -> None:
    parser = argparse.ArgumentParser(description="MathNotes v10.2 real OCR benchmark CLI")
    parser.add_argument("--dataset", default=str(DEFAULT_DATASET))
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_init = sub.add_parser("init-manifest")
    p_init.set_defaults(func=cmd_init_manifest)

    p_base = sub.add_parser("baseline")
    p_base.add_argument("--split", default="dev", choices=["dev", "val", "final"])
    p_base.add_argument("--allow-final", action="store_true")
    p_base.add_argument("--model", default=DEFAULT_MODEL)
    p_base.set_defaults(func=cmd_baseline)

    p_eval = sub.add_parser("eval-refs")
    p_eval.add_argument("--run", required=True)
    p_eval.set_defaults(func=cmd_eval_refs)

    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
