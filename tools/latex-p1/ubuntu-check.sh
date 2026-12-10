#!/usr/bin/env bash
# Run as the desktop user after an offline installation of the test package.
set -euo pipefail
source /etc/os-release
[[ "$ID" == ubuntu && "$VERSION_ID" == 24.04 && "$(dpkg --print-architecture)" == amd64 ]]
[[ "$(id -u)" != 0 && "$(stat -fc %T /sys/fs/cgroup)" == cgroup2fs ]]
here=$(cd -- "$(dirname -- "$0")" && pwd)
results=${1:?Podaj nowy katalog raportu}
mkdir -m 700 -- "$results"
exec > >(tee "$results/ubuntu.log") 2>&1
uname -srmo
cat /etc/os-release
dpkg-query -W mathnotes bubblewrap systemd strace libwebkit2gtk-4.1-0
sysctl kernel.apparmor_restrict_unprivileged_userns
[[ "$(sysctl -n kernel.apparmor_restrict_unprivileged_userns)" == 1 ]]
[[ "$(cat /sys/module/apparmor/parameters/enabled)" == Y ]]
systemctl --user show-environment >/dev/null
profile=/usr/lib/mathnotes/latex-profile
dpkg-query -L mathnotes | grep -Fx "$profile/tectonic"
python3 -B "$here/check.py" "$profile" "$results/fixtures"
pdftotext "$results/fixtures/polski.pdf" "$results/polski.txt"
grep -F 'Zażółć gęślą jaźń' "$results/polski.txt"
pdffonts "$results/fixtures/matematyka.pdf" | tee "$results/fonty.txt"
python3 - "$results/fonty.txt" <<'PY'
from pathlib import Path
import sys
rows = Path(sys.argv[1]).read_text().splitlines()[2:]
if not rows or any(row.split()[-5] != 'yes' for row in rows):
    raise SystemExit('PDF zawiera brakujący lub nieosadzony font')
PY
echo 'T06 Ubuntu: próby techniczne pakietu zakończone.'
