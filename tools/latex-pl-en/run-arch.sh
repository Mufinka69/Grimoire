#!/usr/bin/env bash
# Start the developer build with a previously verified local Arch profile.
set -euo pipefail

check_only=false
if [[ ${1:-} == --check ]]; then
    check_only=true
    shift
fi
if [[ $# != 1 ]]; then
    printf 'Użycie: bash tools/latex-pl-en/run-arch.sh [--check] KATALOG_PROFILU\n' >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "$0")/../.." && pwd)
profile=$(realpath -e -- "$1")
if [[ $(id -u) == 0 || $(uname -m) != x86_64 ]] || ! grep -Eqx 'ID=(arch|"arch")' /etc/os-release; then
    printf 'Uruchom jako zwykły użytkownik Arch x86_64.\n' >&2
    exit 1
fi

/usr/bin/python3 -I - "$root" "$profile" <<'PY'
import hashlib
import json
from pathlib import Path
import sys

repo, profile = map(Path, sys.argv[1:])
manifest = json.loads((repo / "tools/latex-pl-en/profile.json").read_text())
checks = [(profile / "tectonic", "8e92a7bb79095ac05c4a912b4e6ac40cb58f28521203607ea7093948d08d69f2", 32 << 20)]
checks.extend((profile / "bundle" / name, digest, 8 << 20) for name, digest in manifest["files"].items())
for path, digest, max_size in checks:
    if path.is_symlink() or not path.is_file() or path.stat().st_size > max_size:
        sys.exit(f"Brak zgodnego pliku profilu: {path.name}")
    with path.open("rb") as source:
        if hashlib.sha256(source.read(max_size + 1)).hexdigest() != digest:
            sys.exit(f"Niezgodny skrót pliku profilu: {path.name}")
print("Sprawdzono skróty lokalnego silnika i bundla.")
PY

if "$check_only"; then
    exit 0
fi
cd -- "$root"
export MATHNOTES_LOCAL_LATEX_PROFILE="$profile"
export CARGO_TARGET_DIR="$root/src-tauri/target"
pnpm tauri build --features local-latex --no-bundle -- --locked --offline
exec "$CARGO_TARGET_DIR/release/mathnotes"
