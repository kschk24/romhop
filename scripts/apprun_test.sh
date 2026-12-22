#!/usr/bin/env bash
# AppRun must drop the caller's LD_LIBRARY_PATH. v0.1.4 started from its AppImage passes its bundled
# libraries on, and a system shell that loads them exits 127 before the installer starts (TASK-084.22).
# upgrade_test.sh cannot show this on CI: Ubuntu's sh does not load any of those libraries.
# Usage: apprun_test.sh
set -euo pipefail
cd "$(dirname "$0")/.."

appdir=$(mktemp -d)
trap 'rm -rf "$appdir"' EXIT
mkdir -p "$appdir/usr/bin/romhop"
install -m 0755 packaging/linux/AppRun "$appdir/AppRun"
# Stands in for the program: reports what AppRun started it with.
cat >"$appdir/usr/bin/romhop/romhop" <<'STUB'
#!/bin/sh
echo "args=$* libs=${LD_LIBRARY_PATH-unset}"
STUB
chmod 755 "$appdir/usr/bin/romhop/romhop"

got=$(LD_LIBRARY_PATH="$appdir/old-libs" "$appdir/AppRun")
want="args=--appimage-bootstrap libs=unset"
if [ "$got" != "$want" ]; then
    echo "apprun test: expected '$want', got '$got'" >&2
    exit 1
fi
echo "apprun test passed"
