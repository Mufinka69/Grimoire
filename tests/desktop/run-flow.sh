#!/usr/bin/env bash
# Run inside an isolated Xvfb and D-Bus session.
set -euo pipefail
export ATSPI_DBUS_IMPLEMENTATION=dbus-daemon
export GDK_BACKEND=x11
dbus-update-activation-environment ATSPI_DBUS_IMPLEMENTATION
suite=$(cd -- "$(dirname -- "$0")" && pwd)
python3 -B "$suite/editor_flow.py" "${1:?Podaj binarium wydania}" "${2:?Podaj katalog zrzutów}"
