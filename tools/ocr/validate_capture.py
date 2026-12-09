"""Verify the frozen T07 handwritten capture files locally."""

import argparse
import hashlib
import json
import struct
from pathlib import Path

from rehearse import require, valid_rect, verify_asset, verify_png

ASSIGNMENTS = {
    "a": "r01 r04 r07 s01 s04 s07 s10 s13",
    "b": "r02 r05 r08 s02 s05 s08 s11 s14",
    "c": "r03 r06 s03 s06 s09 s12 s15 s16",
}
PARTICIPANTS = {card: name for name, cards in ASSIGNMENTS.items() for card in cards.split()}
CRITICAL = {"r04", "s04", "s09", "s14"}
ANNOTATIONS = {
    "first": "adnotacje/pierwsza.json",
    "second": "adnotacje/druga.json",
    "final": "adnotacje/uzgodniona.json",
}


def has_text(value):
    return isinstance(value, str) and bool(value.strip())


def valid_block(block):
    if not isinstance(block, dict) or not has_text(block.get("content")):
        return False
    if block.get("kind") == "text":
        return set(block) == {"kind", "content"}
    alternatives = block.get("typographicAlternatives", [])
    return (
        block.get("kind") == "math"
        and set(block) <= {"kind", "content", "authorError", "typographicAlternatives"}
        and isinstance(alternatives, list)
        and all(has_text(value) for value in alternatives)
        and type(block.get("authorError", False)) is bool
    )


def validate_annotation(annotation, sample, label):
    require(isinstance(annotation, dict), f"{label}: oczekiwano obiektu adnotacji")
    blocks = annotation.get("blocks")
    require(isinstance(blocks, list) and bool(blocks) and all(map(valid_block, blocks)),
            f"{label}: niepoprawne bloki")
    rects = annotation.get("uncertainties")
    require(isinstance(rects, list) and
            all(valid_rect(rect, sample["width"], sample["height"]) for rect in rects),
            f"{label}: niepoprawne prostokąty")


def validate_capture(directory):
    raw_manifest = (directory / "manifest.json").read_bytes()
    manifest = json.loads(raw_manifest)
    require(has_text(manifest.get("version")), "brak wersji manifestu")
    samples = manifest["samples"]
    require(isinstance(samples, list) and len(samples) == len(PARTICIPANTS),
            "oczekiwano 24 próbek")
    samples_by_id = {sample["id"]: sample for sample in samples}
    require(samples_by_id.keys() == PARTICIPANTS.keys(), "brak, powtórzenie lub nieznane ID karty")
    require(len({sample["sha256"] for sample in samples}) == len(samples), "powtórzenie kadru")
    annotations = {
        role: json.loads(verify_asset(directory, path, manifest["annotations"][role]))
        for role, path in ANNOTATIONS.items()
    }
    for role, journal in annotations.items():
        require(isinstance(journal, dict) and journal.keys() == PARTICIPANTS.keys(),
                f"{role}: niekompletna lista oznaczeń")

    splits_with_uncertainty = set()
    for card, sample in samples_by_id.items():
        split = "development" if card.startswith("r") else "heldout"
        require(sample["participant"] == PARTICIPANTS[card] and sample["split"] == split,
                f"{card}: przydział niezgodny z protokołem")
        width, height = sample["width"], sample["height"]
        require(type(width) is int and type(height) is int and width > 0 and height > 0,
                f"{card}: niepoprawne wymiary")
        path = f"images/{card}.png"
        verify_png(verify_asset(directory, path, sample["sha256"]), width, height, path)

        for role, journal in annotations.items():
            validate_annotation(journal[card], sample, f"{card}/{role}")
        first, second, final = (annotations[role][card] for role in ANNOTATIONS)
        if first != second or first != {key: final[key] for key in ("blocks", "uncertainties")}:
            require(has_text(final.get("adjudication")), f"{card}: brak uzasadnienia rozstrzygnięcia")
        if card in CRITICAL:
            require(any(block.get("authorError") for block in final["blocks"]),
                    f"{card}: brak oznaczenia kontrolowanego błędu autora")
        if final["uncertainties"]:
            splits_with_uncertainty.add(split)

    require(splits_with_uncertainty == {"development", "heldout"},
            "brak oznaczonych obszarów nieczytelnych w jednym z podzbiorów")
    return hashlib.sha256(raw_manifest).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    try:
        checksum = validate_capture(args.directory)
    except (OSError, ValueError, TypeError, KeyError, AttributeError, struct.error) as error:
        parser.exit(1, f"Błąd walidacji: {error}\n")
    print(f"Sprawdzono 24 obrazy i trzy pliki adnotacji. SHA-256 manifestu: {checksum}")


if __name__ == "__main__":
    main()
