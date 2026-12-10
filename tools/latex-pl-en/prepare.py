#!/usr/bin/env python3
"""Build a verified PL+EN bundle from the pinned v33 tar or extracted P1 bundle."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import tarfile
import tempfile


HERE = Path(__file__).resolve().parent


def sha256(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def read_manifest():
    manifest = json.loads((HERE / "profile.json").read_text(encoding="utf-8"))
    index = "".join(
        f"{name}\t{digest}\n" for name, digest in sorted(manifest["files"].items())
        if name != "SHA256SUM"
    )
    if hashlib.sha256(index.encode("ascii")).hexdigest() != manifest["bundleId"]:
        raise ValueError("Identyfikator bundla nie odpowiada zawartości manifestu.")
    return manifest


def verify_bundle(bundle, manifest):
    expected = manifest["files"]
    if bundle.is_symlink() or not bundle.is_dir():
        raise ValueError("Bundle musi być zwykłym katalogiem.")
    if {path.name for path in bundle.iterdir()} != set(expected):
        raise ValueError("Niekompletny lub nadmiarowy zestaw plików bundla.")
    for name, digest in expected.items():
        resource = bundle / name
        if resource.is_symlink() or not resource.is_file() or sha256(resource) != digest:
            raise ValueError(f"Niezgodny typ lub suma pliku {name}.")


def copy_from_archive(upstream, bundle, names, expected_sha256):
    if sha256(upstream) != expected_sha256:
        raise ValueError("Niezgodna suma wejściowego archiwum v33.")
    with tarfile.open(upstream, "r:") as archive:
        for name in sorted(names):
            member = archive.getmember(name)
            if not member.isfile():
                raise ValueError(f"Zasób {name} w archiwum nie jest zwykłym plikiem.")
            with archive.extractfile(member) as source, (bundle / name).open("xb") as target:
                shutil.copyfileobj(source, target)


def prepare(upstream, output):
    manifest = read_manifest()
    if output.exists() or output.is_symlink():
        raise ValueError("Wskaż nieistniejącą ścieżkę wyjściową.")
    generated = set(manifest["generatedFiles"])
    upstream_names = set(manifest["files"]) - generated - {"SHA256SUM"}
    with tempfile.TemporaryDirectory(dir=output.parent, prefix=".latex-pl-en-") as temp:
        bundle = Path(temp) / "bundle"
        bundle.mkdir(mode=0o755)
        if upstream.is_dir():
            for name in sorted(upstream_names):
                source = upstream / name
                if source.is_symlink() or not source.is_file():
                    raise ValueError(f"Zasób {name} w katalogu nie jest zwykłym plikiem.")
                shutil.copyfile(source, bundle / name)
        else:
            copy_from_archive(upstream, bundle, upstream_names, manifest["upstreamArchiveSha256"])
        for name in sorted(generated):
            shutil.copyfile(HERE / name, bundle / name)
        (bundle / "SHA256SUM").write_bytes(manifest["bundleId"].encode("ascii"))
        verify_bundle(bundle, manifest)
        bundle.chmod(0o755)
        for resource in bundle.iterdir():
            resource.chmod(0o644)
        bundle.rename(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    try:
        prepare(args.upstream, args.output)
    except (OSError, ValueError, KeyError, tarfile.TarError) as error:
        raise SystemExit(str(error)) from error
