#!/usr/bin/env python3
"""Run the unchanged P1 isolation suite with the PL+EN profile and a language fixture."""

import argparse
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from prepare import HERE, read_manifest, sha256, verify_bundle


def make_p1_suite():
    spec = importlib.util.spec_from_file_location("latex_p1_check", HERE.parent / "latex-p1" / "check.py")
    suite = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(suite)
    return suite


def verified_runtime(manifest):
    mounts = []
    destinations = set()
    for entry in json.loads(manifest.read_text()):
        source = Path(entry["source"])
        target = Path(entry["target"])
        if (not source.resolve().is_relative_to("/usr/lib") or
                target.parent not in (Path("/usr/lib"), Path("/lib64")) or
                target in destinations or source.name != target.name):
            raise ValueError(f"Niedozwolone montowanie biblioteki {target}.")
        if sha256(source) != entry["sha256"]:
            raise ValueError(f"Niezgodny hash biblioteki {source}.")
        destinations.add(target)
        mounts.append((source, str(target)))
    return tuple(mounts)


def check(profile, report, engine_sha256, runtime_manifest=None):
    suite = make_p1_suite()
    bundle_manifest = read_manifest()
    if runtime_manifest:
        mounts = verified_runtime(runtime_manifest)
        run = suite.run

        def run_with_runtime(helper, mode, *args, **kwargs):
            if mode == "compile":
                kwargs["mounts"] = (*kwargs["mounts"], *mounts)
            return run(helper, mode, *args, **kwargs)

        suite.run = run_with_runtime

    def verify(candidate):
        engine = candidate / "tectonic"
        if engine.is_symlink() or not engine.is_file() or sha256(engine) != engine_sha256:
            raise ValueError("Niezgodne binarium Tectonic.")
        verify_bundle(candidate / "bundle", bundle_manifest)

    with tempfile.TemporaryDirectory(prefix="mathnotes-pl-en-corpus-") as temp:
        corpus = Path(temp) / "corpus"
        shutil.copytree(suite.CORPUS, corpus)
        shutil.copyfile(HERE / "dzielenie.tex", corpus / "dzielenie.tex")
        suite.CORPUS = corpus
        suite.verify_profile = verify
        sys.argv = [sys.argv[0], str(profile), str(report)]
        suite.main()

    # The PDF alone cannot show whether either language's patterns were loaded.
    trace = (report / "dzielenie.strace").read_text()
    for name in ("hyphen.tex", "hyph-pl.tex"):
        if not suite.process_opened(trace, f"/resources/bundle/{name}"):
            raise RuntimeError(f"Format LaTeX nie wczytał pliku {name}.")
    if bundle_manifest["bundleId"] + "-latex-" not in trace:
        raise RuntimeError("Brak identyfikatora bundla PL+EN w ścieżce cache formatu.")
    print("Odczyt wzorców PL i EN oraz osobny identyfikator formatu: OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", type=Path)
    parser.add_argument("report", type=Path)
    parser.add_argument("--engine-sha256", required=True, help="SHA-256 oczekiwanego ELF")
    parser.add_argument("--arch-runtime", type=Path, help="Manifest bibliotek lokalnej budowy na Arch")
    args = parser.parse_args()
    try:
        check(args.profile, args.report, args.engine_sha256, args.arch_runtime)
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        raise SystemExit(str(error)) from error
