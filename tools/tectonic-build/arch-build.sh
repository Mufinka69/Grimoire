#!/usr/bin/env bash
# Produce two clean offline experimental builds against a fixed Arch toolchain.
set -euo pipefail
source_archive=$(realpath -- "${1:?Podaj archiwum źródeł Tectonic}")
vendor_dir=$(realpath -- "${2:?Podaj katalog cargo vendor}")
work=$(realpath -m -- "${3:?Podaj nowy katalog roboczy}")
script_dir=$(cd -- "$(dirname -- "$0")" && pwd)
package_manifest=$(realpath -- "${4:-$script_dir/arch-packages.txt}")
[[ -f "$source_archive" && -d "$vendor_dir" && ! -e "$work" ]]
digest=$(sha256sum "$source_archive")
[[ "${digest%% *}" == 980f2862937cc084eae921ade500c0390c9ae196e973636e0e1b13f5c9479f01 ]]
diff -u "$package_manifest" <(pacman -Q binutils brotli expat fontconfig freetype2 gcc gcc-libs glib2 glibc graphite harfbuzz icu libpng pcre2 pkgconf zlib | LC_ALL=C sort)
[[ "$(rustc -V)" == "rustc 1.100.1 (20ddd0171 2026-11-25)" ]]

mkdir -m 700 -- "$work"
mkdir -- "$work/source"
tar -xf "$source_archive" --strip-components=1 -C "$work/source"
cd -- "$work/source"
lock=$(sha256sum Cargo.lock)
[[ "${lock%% *}" == 4a6e5c44fdb10188005cba9ae6a253fe60d79676b1cef999da669ec71c3850e9 ]]
mkdir -p .cargo
python3 - "$vendor_dir" >.cargo/config.toml <<'PY'
import json
import sys
print('[source.crates-io]\nreplace-with = "vendored-sources"')
print('[source.vendored-sources]\ndirectory = ' + json.dumps(sys.argv[1]))
PY
export CARGO_INCREMENTAL=0 SOURCE_DATE_EPOCH=1785114041 LC_ALL=C TZ=UTC
for round in a b; do
    CARGO_TARGET_DIR="$work/build-$round"       RUSTFLAGS="--remap-path-prefix=$work/build-$round=/mathnotes-build-out --remap-path-prefix=$work=/mathnotes-build --remap-path-prefix=$vendor_dir=/mathnotes-build/vendor"       cargo build --frozen --release -j 4 --bin tectonic --no-default-features --features serialization,external-harfbuzz >"$work/build-$round.log" 2>&1 ||
        { tail -100 "$work/build-$round.log"; exit 1; }
    sha256sum "$work/build-$round/release/tectonic"
done
cmp "$work/build-a/release/tectonic" "$work/build-b/release/tectonic"
