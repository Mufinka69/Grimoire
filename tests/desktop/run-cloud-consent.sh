#!/usr/bin/env bash
# Real native consent regression with an isolated session bus and synthetic key.
# Usage: bash tests/desktop/run-cloud-consent.sh [path-to-release-binary]
set -euo pipefail
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
binary=$(realpath -e -- "${1:-$repo/src-tauri/target/release/mathnotes}")
test_uid=$(id -u)
work=$(mktemp -d /tmp/mathnotes-cloud-consent.XXXXXX)
trap 'rm -rf -- "$work"' EXIT
runtime="/run/user/$test_uid"
cat > "$work/dbus.conf" <<CONFIG
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:path=$runtime/bus</listen>
  <auth>EXTERNAL</auth>
  <standard_session_servicedirs/>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
CONFIG
# The production store only connects to /run/user/<uid>/bus. Mount a private
# runtime there inside bubblewrap, retain host files read-only, isolate networking.
bwrap --unshare-user --unshare-net --die-with-parent \
    --ro-bind / / --bind /tmp /tmp --dev-bind /dev /dev --proc /proc \
    --perms 0700 --tmpfs "$runtime" --chdir "$repo" \
    --setenv XDG_RUNTIME_DIR "$runtime" --setenv ATSPI_DBUS_IMPLEMENTATION dbus-daemon \
    --setenv GDK_BACKEND x11 \
    xvfb-run -a -s '-screen 0 1440x960x24' dbus-run-session --config-file="$work/dbus.conf" -- bash -ec '
        dbus-update-activation-environment ATSPI_DBUS_IMPLEMENTATION
        python3 -B tests/desktop/cloud_ocr_flow.py "$1" "$2" --native-consent
    ' mathnotes-consent "$binary" "$work/images"
