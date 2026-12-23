#!/usr/bin/env bash
# Build the installer AppImage from a stripped release build.
# Requires: cargo, appimagetool on PATH. Release builds run on Ubuntu 22.04 (glibc 2.35).
# APPIMAGE_RUNTIME: runtime file to embed; unset, appimagetool downloads the latest one.
set -euo pipefail
cd "$(dirname "$0")/../.."

CARGO_PROFILE_RELEASE_STRIP=symbols cargo build --release --locked -p romhop

VERSION="$(cargo pkgid -p romhop | sed 's/.*[#@]//')"
APPDIR="packaging/build/AppDir"
OUT="dist/romhop-installer-${VERSION}-x86_64.AppImage"

rm -rf "$APPDIR"
# `--appimage-bootstrap` installs the whole of usr/bin/romhop/.
install -Dm 0755 "${CARGO_TARGET_DIR:-target}/release/romhop" "$APPDIR/usr/bin/romhop/romhop"
# Licenses of the fonts built into the program (JetBrains Mono and IBM Plex Sans, SIL OFL 1.1).
install -m 0644 crates/romhop-gui/assets/fonts/OFL.txt "$APPDIR/usr/bin/romhop/OFL.txt"
install -m 0644 crates/romhop-gui/assets/fonts/IBMPlexSans-OFL.txt "$APPDIR/usr/bin/romhop/IBMPlexSans-OFL.txt"
install -m 0755 packaging/linux/AppRun "$APPDIR/AppRun"
cp packaging/linux/romhop.desktop "$APPDIR/romhop.desktop"
cp docs/design/256.png "$APPDIR/romhop.png"

mkdir -p dist
ARCH=x86_64 appimagetool ${APPIMAGE_RUNTIME:+--runtime-file "$APPIMAGE_RUNTIME"} "$APPDIR" "$OUT"
echo "built $OUT"
