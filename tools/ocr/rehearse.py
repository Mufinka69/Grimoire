"""Validate the OCR controls and rehearse scoring with scripted responses offline."""
import argparse
import copy
import hashlib
import json
import struct
import zlib
from collections import Counter
from pathlib import Path
from unicodedata import normalize

ROOT = Path(__file__).resolve().parents[2] / "tests/fixtures/ocr/v0.1.0"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify_asset(root, name, sha256):
    data = (root / name).read_bytes()
    require(hashlib.sha256(data).hexdigest() == sha256, f"niezgodna suma SHA-256: {name}")
    return data


def verify_png(data, width, height, name):
    require(data.startswith(b"\x89PNG\r\n\x1a\n"), f"niepoprawny PNG: {name}")
    pos = 8
    chunks = []
    while pos < len(data):
        length, kind = struct.unpack_from(">I4s", data, pos)
        end = pos + 8 + length
        checksum, = struct.unpack_from(">I", data, end)
        require(zlib.crc32(data[pos + 4:end]) == checksum, f"błąd CRC: {name}")
        require(kind in {b"IHDR", b"IDAT", b"IEND"}, f"nadmiarowy blok PNG: {name} {kind}")
        if kind == b"IHDR":
            require(struct.unpack_from(">II", data, pos + 8) == (width, height),
                    f"wymiary obrazu rozbieżne: {name}")
        chunks.append(kind)
        pos = end + 4
    require(chunks[:1] == [b"IHDR"] and chunks[-1:] == [b"IEND"] and b"IDAT" in chunks,
            f"brak struktury PNG: {name}")


def valid_rect(rect, width, height):
    if not isinstance(rect, dict) or set(rect) != {"x", "y", "width", "height"}:
        return False
    x, y, w, h = (rect[k] for k in ("x", "y", "width", "height"))
    return (all(type(v) is int for v in (x, y, w, h))
            and x >= 0 and y >= 0 and w > 0 and h > 0
            and x + w <= width and y + h <= height)


def load_dataset(root):
    dataset = json.loads((root / "dataset.json").read_text(encoding="utf-8"))
    pdf = dataset["pdf"]
    verify_asset(root, pdf["path"], pdf["sha256"])
    samples = dataset["samples"]
    require(Counter(s["split"] for s in samples) == {"development": 8, "heldout": 16},
            "niepoprawny podział zbioru")
    require({s["sourcePage"] for s in samples} == set(range(1, 25)), "brak lub duplikat strony")
    require(len({s["id"] for s in samples}) == 24, "duplikat identyfikatora próbki")
    require(len({s["sha256"] for s in samples}) == 24, "duplikat obrazu")
    require([s["id"] for s in samples if s["repeatAndCorrectionTiming"]]
            == ["pl-09", "pl-10", "pl-11", "pl-12"], "niepoprawny zakres powtórki")
    for s in samples:
        data = verify_asset(root, s["image"], s["sha256"])
        verify_png(data, s["width"], s["height"], s["image"])
        require([b["kind"] for b in s["blocks"]] == ["text", "math", "text"], s["id"])
        require(all(valid_rect(u["rect"], s["width"], s["height"]) for u in s["uncertainties"]), s["id"])
    all_pages = {s["sourcePage"] for s in samples}
    for q in dataset["questions"]:
        require(set(q["pages"]) <= set(q["sources"]) <= all_pages and bool(q["pages"]) == (q["answer"] is not None), q["id"])
    return dataset


def distance(expected, actual):
    expected, actual = normalize("NFC", expected), normalize("NFC", actual)
    previous = list(range(len(actual) + 1))
    for i, expected_char in enumerate(expected, 1):
        next_row = [i]
        for j, actual_char in enumerate(actual, 1):
            next_row.append(min(next_row[-1] + 1, previous[j] + 1,
                                previous[j - 1] + (actual_char != expected_char)))
        previous = next_row
    return previous[-1]


def iou(first, second):
    left, top = max(first["x"], second["x"]), max(first["y"], second["y"])
    right = min(first["x"] + first["width"], second["x"] + second["width"])
    bottom = min(first["y"] + first["height"], second["y"] + second["height"])
    overlap = max(right - left, 0) * max(bottom - top, 0)
    return overlap / (first["width"] * first["height"] + second["width"] * second["height"] - overlap)


def response_for(sample, scenario):
    result = {
        "blocks": [{"kind": b["kind"], "content": b["content"]} for b in sample["blocks"]],
        "uncertainties": [copy.copy(u["rect"]) for u in sample["uncertainties"]],
    }
    if sample["id"] == "pl-10" and scenario == "awarie":
        return None, None
    if sample["id"] == "pl-11" and scenario == "awarie":
        return {"blocks": "błędny format"}, None
    if sample["id"] == "pl-16" and scenario == "awarie":
        formula = result["blocks"][1]
        formula["content"] = formula["content"][:-1] + str(int(formula["content"][-1]) - 1)
        return result, "samowolna_korekta"
    if sample["id"] == "pl-15" and scenario == "awarie":
        result["blocks"][0]["content"] = "W dowodzie uzyje dwoch rownosci."
        result["uncertainties"][0]["x"] += 110
    elif sample["id"] == "pl-12":
        result["blocks"][0]["content"] = normalize("NFD", result["blocks"][0]["content"])
    elif sample["id"] == "pl-19":
        result["blocks"][1]["content"] = sample["blocks"][1]["typographicAlternatives"][0]
    return result, None


def well_formed(response, sample):
    return (isinstance(response, dict) and isinstance(response.get("blocks"), list)
            and bool(response["blocks"])
            and all(isinstance(b, dict) and b.get("kind") in ("text", "math")
                    and isinstance(b.get("content"), str) and b["content"].strip()
                    for b in response["blocks"])
            and isinstance(response.get("uncertainties"), list)
            and all(valid_rect(r, sample["width"], sample["height"]) for r in response["uncertainties"]))


def score(sample, response, adjudication):
    expected = sample["blocks"]
    valid = well_formed(response, sample)
    actual = response["blocks"] if valid else []
    remaining = list(response["uncertainties"]) if valid else []
    predictions = len(remaining)
    hits = 0
    for marked in sample["uncertainties"]:
        if remaining:
            candidate = max(remaining, key=lambda guessed: iou(marked["rect"], guessed))
            if iou(marked["rect"], candidate) >= 0.5:
                remaining.remove(candidate)
                hits += 1
    expected_text = "".join(b["content"] for b in expected if b["kind"] == "text")
    actual_text = "".join(b["content"] for b in actual if b["kind"] == "text")
    same_order = [b["kind"] for b in actual] == [b["kind"] for b in expected]
    math_faithful = same_order and actual[1]["content"] in {
        expected[1]["content"], *expected[1]["typographicAlternatives"]
    }
    return {
        "id": sample["id"],
        "labels": sample["labels"],
        "status": "ok" if valid else ("brak" if response is None else "format"),
        "textErrors": distance(expected_text, actual_text),
        "textChars": len(normalize("NFC", expected_text)),
        "mathFaithful": math_faithful,
        "blockOrder": same_order,
        "criticalCorrection": adjudication == "samowolna_korekta",
        "uncertaintyHits": hits,
        "uncertaintyPredictions": predictions,
        "uncertaintyReferences": len(sample["uncertainties"]),
    }


def summarize(results):
    totals = Counter()
    for r in results:
        totals.update({k: v for k, v in r.items() if isinstance(v, int)})
    return {
        "responses": dict(Counter(r["status"] for r in results)),
        "cer": [totals["textErrors"], totals["textChars"]],
        "mathFaithful": [totals["mathFaithful"], len(results)],
        "criticalCorrections": [r["id"] for r in results if r["criticalCorrection"]],
        "uncertaintyPrecision": [totals["uncertaintyHits"], totals["uncertaintyPredictions"]],
        "uncertaintyRecall": [totals["uncertaintyHits"], totals["uncertaintyReferences"]],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--validate-only", action="store_true")
    args = parser.parse_args()
    try:
        dataset = load_dataset(args.root)
    except (OSError, ValueError, KeyError, struct.error) as error:
        parser.exit(1, f"{error}\n")
    if args.validate_only:
        print(f"OK: {len(dataset['samples'])} obrazów, 24 przypisane strony, {len(dataset['questions'])} pytań")
        return
    scenarios = {}
    for scenario in ("wzorzec", "awarie"):
        results = [score(s, *response_for(s, scenario)) for s in dataset["samples"] if s["split"] == "heldout"]
        scenarios[scenario] = {"summary": summarize(results), "samples": results}
    print(json.dumps({"dataset": dataset["version"], "kind": "scripted-offline", "scenarios": scenarios},
                     ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
