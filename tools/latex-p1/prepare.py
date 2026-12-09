#!/usr/bin/env python3
"""Extract the pinned proof profile from separately downloaded upstream archives."""

import argparse
import json
from pathlib import Path
import shutil
import tarfile
import tempfile

from check import HERE, sha256, verify_profile


def copy_member(archive, name, path):
    member = archive.getmember(name)
    if not member.isfile():
        raise ValueError(f"Plik {name} w archiwum ma nieobsługiwany typ.")
    with archive.extractfile(member) as source, path.open("xb") as target:
        shutil.copyfileobj(source, target)


def prepare(engine, bundle, output):
    manifest = json.loads((HERE / "profile.json").read_text())
    if sha256(engine) != manifest["engineArchiveSha256"]:
        raise ValueError("Niezgodna suma archiwum Tectonic.")
    if sha256(bundle) != manifest["bundleArchiveSha256"]:
        raise ValueError("Niezgodna suma archiwum bundla TeX.")
    if output.exists():
        raise ValueError("Użyj nowej ścieżki dla przygotowanego profilu.")
    with tempfile.TemporaryDirectory(dir=output.parent, prefix=".latex-p1-") as temp:
        profile = Path(temp) / "profile"
        resources = profile / "bundle"
        resources.mkdir(parents=True)
        with tarfile.open(engine, "r:gz") as archive:
            copy_member(archive, "tectonic", profile / "tectonic")
        (profile / "tectonic").chmod(0o755)
        with tarfile.open(bundle, "r:") as archive:
            for name in manifest["files"]:
                copy_member(archive, name, resources / name)
        verify_profile(profile)
        profile.rename(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", type=Path)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    try:
        prepare(args.engine, args.bundle, args.output)
    except (OSError, ValueError, tarfile.TarError) as error:
        raise SystemExit(str(error)) from error
