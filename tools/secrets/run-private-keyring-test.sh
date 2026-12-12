#!/usr/bin/env bash
# Odtwarzalna próba T24 (Linux Secret Service) w całkowicie odizolowanej,
# jednorazowej sesji D-Bus. Nigdy nie dotyka prywatnego portfela ani KWallet
# użytkownika i nie używa prawdziwych kluczy API.
#
# Kody wyjścia:
#   0 — oba testy (brak usługi oraz pełny cykl + blokada) przeszły,
#   2 — przeszedł test braku usługi, ale brak bezgłowego demona Secret Service
#       (gnome-keyring-daemon) w środowisku (blokada środowiskowa, NIE PASS),
#   1 — błąd testu lub brak dbus-daemon.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
MANIFEST="$ROOT_DIR/src-tauri/Cargo.toml"
ORIG_CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
ORIG_RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"

if ! command -v dbus-daemon >/dev/null 2>&1; then
    echo "ERROR: dbus-daemon is required to run isolated D-Bus tests." >&2
    exit 1
fi

run_in_isolated_bus() {
    local mode="$1"
    local tdir
    tdir="$(mktemp -d /tmp/mathnotes-t24.XXXXXX)"
    chmod 700 "$tdir"
    mkdir -p "$tdir/data" "$tdir/config" "$tdir/cache" "$tdir/runtime"
    chmod 700 "$tdir/runtime"

    local dbus_pid=""
    local keyring_pid=""
    cleanup() {
        if [[ -n "$keyring_pid" ]]; then
            kill "$keyring_pid" 2>/dev/null || true
            wait "$keyring_pid" 2>/dev/null || true
        fi
        if [[ -n "$dbus_pid" ]]; then
            kill "$dbus_pid" 2>/dev/null || true
            wait "$dbus_pid" 2>/dev/null || true
        fi
        rm -rf "$tdir"
    }
    trap cleanup RETURN

    dbus-daemon --session --address="unix:path=$tdir/bus" --nofork --nopidfile &
    dbus_pid=$!
    sleep 0.3

    export MATHNOTES_T24_TEST_DIR="$tdir"
    export DBUS_SESSION_BUS_ADDRESS="unix:path=$tdir/bus"
    export XDG_DATA_HOME="$tdir/data"
    export XDG_CONFIG_HOME="$tdir/config"
    export XDG_CACHE_HOME="$tdir/cache"
    export XDG_RUNTIME_DIR="$tdir/runtime"

    if [[ "$mode" == "absent" ]]; then
        HOME="$tdir" CARGO_HOME="$ORIG_CARGO_HOME" RUSTUP_HOME="$ORIG_RUSTUP_HOME" \
            cargo test --locked --manifest-path "$MANIFEST" --offline --lib \
            ai::secrets::tests::linux_absent_service_is_unavailable -- --ignored --exact
        return $?
    fi

    # Disposable unlocked keyring in isolated HOME/XDG directories only.
    printf 'mathnotes-disposable-test-passphrase\n' | \
        HOME="$tdir" gnome-keyring-daemon --unlock --components=secrets --foreground >/dev/null 2>&1 &
    keyring_pid=$!
    sleep 0.5

    HOME="$tdir" CARGO_HOME="$ORIG_CARGO_HOME" RUSTUP_HOME="$ORIG_RUSTUP_HOME" \
        cargo test --locked --manifest-path "$MANIFEST" --offline --lib \
        ai::secrets::tests::linux_private_keyring_lifecycle_and_lock -- --ignored --exact
}

echo "==> Etap 1/2: prywatna sesja D-Bus bez demona Secret Service"
run_in_isolated_bus absent

echo "==> Etap 2/2: prywatna sesja D-Bus z jednorazowym demonem Secret Service"
if ! command -v gnome-keyring-daemon >/dev/null 2>&1; then
    echo "BLOCKED: brak gnome-keyring-daemon w środowisku (ksecretd wymaga interaktywnego promptu GUI)." >&2
    echo "Uruchom ten skrypt na Ubuntu 24.04 LTS lub Arch z zainstalowanym gnome-keyring." >&2
    exit 2
fi

run_in_isolated_bus keyring
