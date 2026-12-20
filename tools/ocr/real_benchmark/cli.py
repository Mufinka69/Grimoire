"""Reproducible CLI for the v10.2 real handwritten math notes OCR benchmark.

Usage:
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli init-manifest
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli baseline --split dev
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli preprocess-study --split dev
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli strategy-study --split dev --variant v2_orient_illum
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli param-study --split dev --variant v2_orient_illum
  PYTHONPATH=tools/ocr python3 -m real_benchmark.cli eval-refs --run private_ocr_dataset/runs/<run>.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any

from PIL import Image

from .dataset import build_manifest, verify_originals_intact
from .metrics import score_pair
from .preprocess import (
    VARIANT_NAMES,
    apply_variant,
    detect_90_orientation_geometric,
    detect_orientation_local_ollama,
)
from .reference_import import REFERENCE_SCHEMA_EXAMPLE, load_references
from .runner import (
    DEFAULT_MODEL,
    PROMPT_V2_SYSTEM,
    PROMPT_V2_VERSION,
    PROMPT_V3_SYSTEM,
    PROMPT_V3_VERSION,
    finalize_run_artifact,
    image_to_clean_png_bytes,
    isolated_ollama_session,
    load_image_as_clean_png_bytes,
    parse_and_enrich_ocr_response,
)
from .strategies import run_strategy_a, run_strategy_b, run_strategy_c

DEFAULT_DATASET = Path("private_ocr_dataset")


def _load_split_items(root: Path, split_name: str, allow_final: bool = False) -> list[dict[str, Any]]:
    if split_name == "final" and not allow_final:
        raise SystemExit("Refusing to touch 'final' holdout split without explicit --allow-final!")
    manifest = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
    return [x for x in manifest["items"] if x["split"] == split_name]


def _load_or_detect_orientations(
    root: Path,
    client: Any,
    model: str,
    items: list[dict[str, Any]],
    force: bool = False,
) -> dict[str, dict[str, Any]]:
    orient_file = root / "orientations_nonfinal.json"
    orientations: dict[str, dict[str, Any]] = {}
    if orient_file.is_file() and not force:
        orientations = json.loads(orient_file.read_text(encoding="utf-8"))

    changed = force
    for item in items:
        if item["split"] == "final":
            continue
        item_id = item["id"]
        if item_id in orientations and not force:
            continue
        img_path = root / "images" / item["filename"]
        with Image.open(img_path) as im:
            geo_deg = detect_90_orientation_geometric(im)
            ai_deg, conf = detect_orientation_local_ollama(client, model, im)
        orientations[item_id] = {
            "split": item["split"],
            "geometricHintDeg": geo_deg,
            "localOllamaCwDeg": ai_deg,
            "confidence": conf,
            "detectorVersion": "consensus-upright-v2",
        }
        changed = True
        print(
            f"[orient] {item_id} ({item['split']}): geo={geo_deg}deg consensus={ai_deg}deg (conf={conf})",
            flush=True,
        )
    if changed:
        orient_file.write_text(json.dumps(orientations, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return orientations


def cmd_summary(args: argparse.Namespace) -> None:
    root = Path(args.dataset)
    runs_dir = root / "runs"
    if not runs_dir.is_dir():
        print("[]")
        return
    rows = []
    for p in sorted(runs_dir.glob("*.json")):
        d = json.loads(p.read_text(encoding="utf-8"))
        s = d.get("summary", {})
        rows.append({
            "file": p.name,
            "runLabel": d.get("runLabel"),
            "split": d.get("split"),
            "prompt": d.get("promptVersion"),
            "strategy": d.get("strategy"),
            "variant": d.get("variant"),
            "n": s.get("count"),
            "jsonValid": s.get("jsonValidCount"),
            "normSyntax": s.get("normSyntaxValidCount"),
            "normKatex": s.get("normKatexCleanCount"),
            "blocks": s.get("totalBlocks"),
            "matrices": s.get("totalMatricesDetected"),
            "piecewise": s.get("totalPiecewiseDetected"),
            "chars": s.get("totalOutputChars"),
            "avgMs": s.get("avgDurationMs"),
            "peakVramMiB": s.get("peakVramMiB"),
            "peakRamMiB": s.get("peakRamMiB"),
        })
    print(json.dumps(rows, indent=2))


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
    items = _load_split_items(root, args.split, args.allow_final)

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
                f"rep={rec['repetitionRatio']} vram={rec['vramPeakMiB']}MiB ram={rec['ramPeakMiB']}MiB",
                flush=True,
            )
            results.append(rec)

    out_path = root / "runs" / f"baseline_v10_2_{args.split}.json"
    safe_report = finalize_run_artifact(
        run_label=f"baseline_v10_2_{args.split}",
        split=args.split,
        model_info=model_info,
        prompt_version=PROMPT_V2_VERSION,
        strategy="A_full_page_baseline",
        variant="v0_raw_png",
        items=results,
        out_path=out_path,
    )
    print(json.dumps(safe_report, indent=2))


def cmd_preprocess_study(args: argparse.Namespace) -> None:
    root = Path(args.dataset)
    items = _load_split_items(root, args.split, allow_final=False)
    variants = args.variants.split(",") if args.variants else ["v0_raw_png", *VARIANT_NAMES]
    options = {
        "num_ctx": args.num_ctx,
        "num_predict": args.num_predict,
        "temperature": 0.2,
        "top_p": 0.95,
        "repeat_penalty": 1.15,
    }

    all_summaries: list[dict[str, Any]] = []
    with isolated_ollama_session() as client:
        model_info = client.verify_model(args.model)
        orientations = _load_or_detect_orientations(
            root, client, args.model, items, force=getattr(args, "redetect_orient", False)
        )

        # Materialize every variant image separately (originals untouched!)
        variant_meta_index: dict[str, Any] = {}
        for variant in variants:
            v_dir = root / "variants" / variant
            v_dir.mkdir(parents=True, exist_ok=True)
            results: list[dict[str, Any]] = []
            variant_meta_index[variant] = {}
            for item in items:
                img_path = root / "images" / item["filename"]
                cw_deg = int(orientations.get(item["id"], {}).get("localOllamaCwDeg", 0))
                with Image.open(img_path) as im:
                    proc_img, vmeta = apply_variant(im, variant, orientation_cw=cw_deg)
                out_img_path = v_dir / f"{item['id']}.png"
                png_bytes = image_to_clean_png_bytes(proc_img)
                out_img_path.write_bytes(png_bytes)
                png_sha = hashlib.sha256(png_bytes).hexdigest()
                vmeta["sha256"] = png_sha
                vmeta["width"] = proc_img.width
                vmeta["height"] = proc_img.height
                vmeta["byteLength"] = len(png_bytes)
                variant_meta_index[variant][item["id"]] = vmeta

                try:
                    resp = client.chat_ocr(
                        model=args.model,
                        image_png_bytes=png_bytes,
                        system_prompt=PROMPT_V3_SYSTEM,
                        options=options,
                    )
                    rec = parse_and_enrich_ocr_response(
                        item["id"], png_sha, proc_img.width, proc_img.height, resp
                    )
                except Exception as exc:
                    rec = parse_and_enrich_ocr_response(
                        item["id"], png_sha, proc_img.width, proc_img.height, {},
                        error=f"{type(exc).__name__}: {exc}",
                    )
                rec["variantMeta"] = vmeta
                print(
                    f"[{variant}] {rec['id']} ({proc_img.width}x{proc_img.height}): {rec['durationMs']}ms "
                    f"done={rec['doneReason']} json={rec['jsonValid']} tok={rec['promptEvalCount']}/{rec['evalCount']} "
                    f"blk={rec['blockCount']} mat={rec['matrixCount']} pw={rec['piecewiseCount']} "
                    f"chars={rec['outputChars']} rep={rec['repetitionRatio']}",
                    flush=True,
                )
                results.append(rec)

            safe_report = finalize_run_artifact(
                run_label=f"preprocess_{variant}_{args.split}",
                split=args.split,
                model_info=model_info,
                prompt_version=PROMPT_V3_VERSION,
                strategy="A_full_page",
                variant=variant,
                items=results,
                out_path=root / "runs" / f"preprocess_{variant}_{args.split}.json",
            )
            all_summaries.append(safe_report)

    (root / "variants" / f"meta_{args.split}.json").write_text(
        json.dumps(variant_meta_index, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    ok, errs = verify_originals_intact(root)
    print(json.dumps({
        "originalsIntact": ok,
        "errors": errs,
        "orientations": orientations,
        "summaries": [
            {
                "variant": s["variant"],
                "summary": s["summary"],
                "rows": s["rows"],
            }
            for s in all_summaries
        ],
    }, indent=2))


def cmd_strategy_study(args: argparse.Namespace) -> None:
    root = Path(args.dataset)
    items = _load_split_items(root, args.split, allow_final=False)
    options = {
        "num_ctx": args.num_ctx,
        "num_predict": args.num_predict,
        "temperature": 0.2,
        "top_p": 0.95,
        "repeat_penalty": 1.15,
    }
    variant = args.variant

    reports: list[dict[str, Any]] = []
    with isolated_ollama_session() as client:
        model_info = client.verify_model(args.model)
        orientations = _load_or_detect_orientations(
            root, client, args.model, items, force=getattr(args, "redetect_orient", False)
        )

        prepared_imgs: dict[str, Image.Image] = {}
        v_dir = root / "variants" / variant
        v_dir.mkdir(parents=True, exist_ok=True)
        for item in items:
            img_path = root / "images" / item["filename"]
            cw_deg = int(orientations.get(item["id"], {}).get("localOllamaCwDeg", 0))
            with Image.open(img_path) as im:
                proc_img, _ = apply_variant(im, variant, orientation_cw=cw_deg)
            (v_dir / f"{item['id']}.png").write_bytes(image_to_clean_png_bytes(proc_img))
            prepared_imgs[item["id"]] = proc_img

        # Strategy A: Full page
        res_a = []
        for item in items:
            rec = run_strategy_a(
                client,
                model=args.model,
                sample_id=item["id"],
                img=prepared_imgs[item["id"]],
                system_prompt=PROMPT_V3_SYSTEM,
                options=options,
            )
            print(
                f"[StratA:{args.split}] {rec['id']}: {rec['durationMs']}ms json={rec['jsonValid']} "
                f"blk={rec['blockCount']} mat={rec['matrixCount']} pw={rec['piecewiseCount']} chars={rec['outputChars']}",
                flush=True,
            )
            res_a.append(rec)
        rep_a = finalize_run_artifact(
            run_label=f"strategy_A_{variant}_{args.split}",
            split=args.split,
            model_info=model_info,
            prompt_version=PROMPT_V3_VERSION,
            strategy="A_full_page",
            variant=variant,
            items=res_a,
            out_path=root / "runs" / f"strategy_A_{variant}_{args.split}.json",
        )
        reports.append(rep_a)

        # Strategy B: Block segmented
        res_b = []
        for item in items:
            rec = run_strategy_b(
                client,
                model=args.model,
                sample_id=item["id"],
                img=prepared_imgs[item["id"]],
                system_prompt=PROMPT_V3_SYSTEM,
                options=options,
                max_bands=3,
            )
            print(
                f"[StratB:{args.split}] {rec['id']}: {rec['durationMs']}ms json={rec['jsonValid']} "
                f"calls={rec['strategyMeta']['calls']} blk={rec['blockCount']} mat={rec['matrixCount']} "
                f"pw={rec['piecewiseCount']} chars={rec['outputChars']}",
                flush=True,
            )
            res_b.append(rec)
        rep_b = finalize_run_artifact(
            run_label=f"strategy_B_{variant}_{args.split}",
            split=args.split,
            model_info=model_info,
            prompt_version=PROMPT_V3_VERSION,
            strategy="B_block_segmented",
            variant=variant,
            items=res_b,
            out_path=root / "runs" / f"strategy_B_{variant}_{args.split}.json",
        )
        reports.append(rep_b)

        # Strategy C: Hybrid (reusing Pass 1 from Strategy A + targeted crop refinement)
        res_c = []
        for item, p1 in zip(items, res_a):
            rec = run_strategy_c(
                client,
                model=args.model,
                sample_id=item["id"],
                img=prepared_imgs[item["id"]],
                system_prompt=PROMPT_V3_SYSTEM,
                options=options,
                pass1_cached=p1,
                max_refinements=2,
            )
            refs_applied = sum(1 for r in rec["strategyMeta"]["refinements"] if r.get("applied"))
            print(
                f"[StratC:{args.split}] {rec['id']}: {rec['durationMs']}ms json={rec['jsonValid']} "
                f"calls={rec['strategyMeta']['calls']} applied={refs_applied} blk={rec['blockCount']} "
                f"mat={rec['matrixCount']} pw={rec['piecewiseCount']} chars={rec['outputChars']}",
                flush=True,
            )
            res_c.append(rec)
        rep_c = finalize_run_artifact(
            run_label=f"strategy_C_{variant}_{args.split}",
            split=args.split,
            model_info=model_info,
            prompt_version=PROMPT_V3_VERSION,
            strategy="C_hybrid_refine",
            variant=variant,
            items=res_c,
            out_path=root / "runs" / f"strategy_C_{variant}_{args.split}.json",
        )
        reports.append(rep_c)

    print(json.dumps({"split": args.split, "variant": variant, "reports": reports}, indent=2))


def cmd_param_study(args: argparse.Namespace) -> None:
    root = Path(args.dataset)
    items = _load_split_items(root, args.split, allow_final=False)
    variant = args.variant
    configs = [
        {"label": "ctx8192_pred4096", "num_ctx": 8192, "num_predict": 4096},
        {"label": "ctx8192_pred6144", "num_ctx": 8192, "num_predict": 6144},
        {"label": "ctx12288_pred6144", "num_ctx": 12288, "num_predict": 6144},
        {"label": "ctx16384_pred8192", "num_ctx": 16384, "num_predict": 8192},
    ]

    reports: list[dict[str, Any]] = []
    with isolated_ollama_session() as client:
        model_info = client.verify_model(args.model)
        orientations = _load_or_detect_orientations(
            root, client, args.model, items, force=getattr(args, "redetect_orient", False)
        )
        prepared_imgs: dict[str, Image.Image] = {}
        for item in items:
            img_path = root / "images" / item["filename"]
            cw_deg = int(orientations.get(item["id"], {}).get("localOllamaCwDeg", 0))
            with Image.open(img_path) as im:
                proc_img, _ = apply_variant(im, variant, orientation_cw=cw_deg)
            prepared_imgs[item["id"]] = proc_img

        for cfg in configs:
            opts = {
                "num_ctx": cfg["num_ctx"],
                "num_predict": cfg["num_predict"],
                "temperature": 0.2,
                "top_p": 0.95,
                "repeat_penalty": 1.15,
            }
            rows = []
            for item in items:
                rec = run_strategy_a(
                    client,
                    model=args.model,
                    sample_id=item["id"],
                    img=prepared_imgs[item["id"]],
                    system_prompt=PROMPT_V3_SYSTEM,
                    options=opts,
                )
                print(
                    f"[param:{cfg['label']}] {rec['id']}: {rec['durationMs']}ms done={rec['doneReason']} "
                    f"json={rec['jsonValid']} tok={rec['promptEvalCount']}/{rec['evalCount']} "
                    f"vram={rec['vramPeakMiB']}MiB ram={rec['ramPeakMiB']}MiB",
                    flush=True,
                )
                rows.append(rec)
            rep = finalize_run_artifact(
                run_label=f"param_{cfg['label']}_{variant}_{args.split}",
                split=args.split,
                model_info=model_info,
                prompt_version=PROMPT_V3_VERSION,
                strategy=f"A_full_page_{cfg['label']}",
                variant=variant,
                items=rows,
                out_path=root / "runs" / f"param_{cfg['label']}_{variant}_{args.split}.json",
            )
            reports.append({"config": cfg, "summary": rep["summary"], "rows": rep["rows"]})

    print(json.dumps({"split": args.split, "variant": variant, "paramSweep": reports}, indent=2))


def _validate_run_split(root: Path, run: dict, allow_final: bool) -> str:
    split = run.get("split")
    if split not in {"dev", "val", "final"} or (split == "final" and not allow_final):
        raise SystemExit("Invalid split or missing --allow-final for held-out data")
    manifest = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
    allowed = {item["id"] for item in manifest["items"] if item["split"] == split}
    identifiers = [item["id"] for item in run.get("results", [])]
    if len(identifiers) != len(set(identifiers)) or not set(identifiers) <= allowed:
        raise SystemExit("Run contains repeated, unknown or out-of-split samples")
    return split


def cmd_eval_refs(args: argparse.Namespace) -> None:
    root = Path(args.dataset)
    run_data = json.loads(Path(args.run).read_text(encoding="utf-8"))
    split = _validate_run_split(root, run_data, args.allow_final)
    refs_info = load_references(root, split)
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
        "canDeclareAccuracy": bool(per_page),
        "runLabel": run_data.get("runLabel"),
        "evaluatedPages": len(per_page),
        "perPage": per_page,
    }, indent=2))


def cmd_import_cloud(args: argparse.Namespace) -> None:
    from .cloud import import_cloud_run

    root = Path(args.dataset).resolve()
    # Raw output stays in the already ignored private dataset tree.
    output = (root / "runs" / args.name).resolve()
    if output.parent != (root / "runs").resolve() or output.suffix != ".json":
        raise SystemExit("Use a JSON filename within the dataset runs directory")
    mapping = json.loads(Path(args.mapping).read_text(encoding="utf-8"))
    run = import_cloud_run(root, Path(args.database), mapping, args.split, args.allow_final)
    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("x", encoding="utf-8") as file:
        json.dump(run, file, ensure_ascii=False, indent=2)
    print(json.dumps({"imported": len(run["results"]), "split": run["split"]}))


def cmd_compare_cloud(args: argparse.Namespace) -> None:
    from .cloud import compare_cloud_runs

    runs = [json.loads(Path(path).read_text(encoding="utf-8")) for path in args.runs]
    for run in runs:
        _validate_run_split(Path(args.dataset), run, args.allow_final)
    print(json.dumps(compare_cloud_runs(runs), indent=2))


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

    p_prep = sub.add_parser("preprocess-study")
    p_prep.add_argument("--split", default="dev", choices=["dev", "val"])
    p_prep.add_argument("--variants", default="")
    p_prep.add_argument("--redetect-orient", action="store_true")
    p_prep.add_argument("--num-ctx", type=int, default=12288)
    p_prep.add_argument("--num-predict", type=int, default=4096)
    p_prep.add_argument("--model", default=DEFAULT_MODEL)
    p_prep.set_defaults(func=cmd_preprocess_study)

    p_sum = sub.add_parser("summary")
    p_sum.set_defaults(func=cmd_summary)

    p_strat = sub.add_parser("strategy-study")
    p_strat.add_argument("--split", default="dev", choices=["dev", "val"])
    p_strat.add_argument("--variant", default="v2_orient_illum")
    p_strat.add_argument("--num-ctx", type=int, default=12288)
    p_strat.add_argument("--num-predict", type=int, default=4096)
    p_strat.add_argument("--model", default=DEFAULT_MODEL)
    p_strat.set_defaults(func=cmd_strategy_study)

    p_param = sub.add_parser("param-study")
    p_param.add_argument("--split", default="dev", choices=["dev", "val"])
    p_param.add_argument("--variant", default="v2_orient_illum")
    p_param.add_argument("--model", default=DEFAULT_MODEL)
    p_param.set_defaults(func=cmd_param_study)

    p_eval = sub.add_parser("eval-refs")
    p_eval.add_argument("--run", required=True)
    p_eval.add_argument("--allow-final", action="store_true")
    p_eval.set_defaults(func=cmd_eval_refs)

    p_cloud = sub.add_parser("import-cloud")
    p_cloud.add_argument("--database", required=True)
    p_cloud.add_argument("--mapping", required=True)
    p_cloud.add_argument("--split", choices=["dev", "val", "final"], required=True)
    p_cloud.add_argument("--allow-final", action="store_true")
    p_cloud.add_argument("--name", required=True)
    p_cloud.set_defaults(func=cmd_import_cloud)

    p_compare = sub.add_parser("compare-cloud")
    p_compare.add_argument("--runs", nargs="+", required=True)
    p_compare.add_argument("--allow-final", action="store_true")
    p_compare.set_defaults(func=cmd_compare_cloud)

    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
