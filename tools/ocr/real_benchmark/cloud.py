"""Offline import of consented native cloud OCR runs from the durable AI ledger.

No API clients or credentials are used. A human supplies a mapping from the
frozen dataset page to the exact prepared-image SHA-256 and attempt ID.
"""
from __future__ import annotations

from collections import defaultdict
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import sqlite3
from contextlib import closing
from typing import Any
from uuid import UUID

from .metrics import compute_cer_wer, validate_latex_batch

CLOUD_PROVIDERS = {"openai", "anthropic", "gemini"}


def import_cloud_run(
    root: Path, database: Path, mapping: list[dict[str, Any]], split: str,
    allow_final: bool = False,
) -> dict[str, Any]:
    if split == "final" and not allow_final:
        raise ValueError("Held-out split requires --allow-final")
    if split not in {"dev", "val", "final"} or not mapping:
        raise ValueError("Choose a nonempty mapping for one frozen split")
    manifest = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
    sample_ids = {row["id"] for row in manifest["items"] if row["split"] == split}
    results = []
    seen_samples: set[str] = set()
    seen_attempts: set[str] = set()
    target = None
    with closing(sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA query_only=ON")
        for entry in mapping:
            sample = entry["sampleId"]
            attempt = entry["attemptId"]
            if sample not in sample_ids or sample in seen_samples or attempt in seen_attempts:
                raise ValueError("Unknown, out-of-split or repeated sample/attempt")
            row = db.execute(
                """SELECT manifest, manifest_hash, approval, authorization, session_id, status, response, usage,
                          reserved, actual_cost, cost_kind, failure
                   FROM ai_attempts WHERE id = ?""", (attempt,),
            ).fetchone()
            if row is None or row["approval"] != "manual" or row["status"] == "running":
                raise ValueError("Missing or nonterminal manually approved OCR attempt")
            if sha256(row["manifest"].encode()).hexdigest() != row["manifest_hash"]:
                raise ValueError("Invalid manifest hash")
            approved = json.loads(row["manifest"])
            if (approved.get("attempt") != attempt
                or approved.get("imageSha256") != entry["preparedSha256"]
                or approved.get("target", {}).get("provider") not in CLOUD_PROVIDERS
                or approved.get("schemaVersion") is None):
                raise ValueError("Attempt is not the mapped cloud OCR manifest")
            proof = json.loads(row["authorization"] or "{}")
            if (proof.get("mode") != "manual" or proof.get("task") != "transcribe"
                or proof.get("imageSha256") != approved["imageSha256"]
                or proof.get("sessionId") != row["session_id"]
                or type(proof.get("reservedMicrousd")) is not int
                or proof["reservedMicrousd"] != row["reserved"]
                or approved.get("reservedMicrousd") != row["reserved"]):
                raise ValueError("Invalid native OCR authorization proof")
            try:
                for field in ("id", "sessionId", "credentialRevision"):
                    UUID(proof[field])
            except (ValueError, KeyError, TypeError, AttributeError) as exc:
                raise ValueError("Missing or invalid native authorization identifier") from exc
            identity = {
                **approved["target"],
                "catalogVersion": approved.get("modelVersion"),
                "policyVersion": approved["policyVersion"],
                "schemaVersion": approved["schemaVersion"],
                "requestVersion": approved.get("requestVersion"),
                "outputCap": approved["outputCap"],
                "priceVersion": approved.get("priceVersion"),
            }
            if target is not None and target != identity:
                raise ValueError("Use one model, price, prompt and cap per run")
            target = identity
            # Interrupted operations may have no response envelope.
            response = json.loads(row["response"]) if row["response"] else {}
            if response and response.get("format") != "ocr-structured-response-v1":
                raise ValueError("Unexpected OCR response format")
            valid = row["status"] == "complete" and isinstance(response.get("latex"), str)
            raw = response.get("rawModelResponse")
            transcript = json.loads(raw) if valid and raw else None
            usage = json.loads(row["usage"]) if row["usage"] else {}
            results.append({
                "id": sample, "attemptId": attempt, "imageSha256": approved["imageSha256"],
                "width": approved["width"], "height": approved["height"],
                "durationMs": response.get("durationMs"), "doneReason": row["status"],
                "jsonValid": valid, "error": row["failure"],
                "rawJson": raw, "transcript": transcript,
                "rawLatex": response.get("rawLatex") or "",
                "normalizedLatex": response.get("latex") or "",
                "normalizationRules": response.get("normalizationNotes") or [],
                "promptEvalCount": usage.get("inputTokens"), "evalCount": usage.get("outputTokens"),
                "usageFinal": usage.get("final"), "costKind": row["cost_kind"],
                "costMicrousd": row["actual_cost"], "reservedMicrousd": row["reserved"],
            })
            seen_samples.add(sample)
            seen_attempts.add(attempt)
    for field, key in [("rawLatex", "rawSyntax"), ("normalizedLatex", "normSyntax")]:
        validated = validate_latex_batch([{"id": r["id"], "latex": r[field]} for r in results])
        for row in results:
            row[key] = validated.get(row["id"], {}) if row["jsonValid"] else {}
    return {
        "schemaVersion": "real-ocr-run-v1", "runLabel": "cloud-ledger",
        "split": split, "model": target, "promptVersion": target["policyVersion"],
        "strategy": "manual-full-page", "variant": "native-prepared",
        "referenceAccuracyDeclared": False, "results": results,
    }


def compare_cloud_runs(runs: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Compare costs/latency/validity and repeatability for identical configurations."""
    groups: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for run in runs:
        key = json.dumps({"split": run["split"], "model": run["model"]}, sort_keys=True)
        groups[key].extend(run["results"])
    summaries = []
    for key, rows in groups.items():
        by_page: dict[tuple[str, str], list[str]] = defaultdict(list)
        attempts = set()
        for row in rows:
            if row["attemptId"] in attempts:
                raise ValueError("Duplicate attempt in comparison")
            attempts.add(row["attemptId"])
            if row["jsonValid"]:
                by_page[(row["id"], row["imageSha256"])].append(row["normalizedLatex"])
        distances = [
            compute_cer_wer(a, b)["cerCanonical"]
            for texts in by_page.values() for a, b in combinations(texts, 2)
        ]
        times = [r["durationMs"] for r in rows if r["durationMs"] is not None]
        confirmed = [r["costMicrousd"] for r in rows if r["costKind"] == "confirmed" and r["costMicrousd"] is not None]
        conservative = [r["costMicrousd"] for r in rows if r["costKind"] == "conservative" and r["costMicrousd"] is not None]
        summaries.append({
            **json.loads(key), "attempts": len(rows),
            "complete": sum(r["jsonValid"] for r in rows),
            "syntaxValid": sum(bool(r["normSyntax"].get("syntaxValid")) for r in rows),
            "meanDurationMs": round(sum(times) / len(times)) if times else None,
            "reportedCostMicrousd": sum(confirmed), "reportedCostCount": len(confirmed),
            "conservativeCostMicrousd": sum(conservative), "conservativeCostCount": len(conservative),
            "unknownCostCount": len(rows) - len(confirmed) - len(conservative),
            "repeatPairs": len(distances),
            "meanPairwiseCanonicalCer": sum(distances) / len(distances) if distances else None,
        })
    return summaries
