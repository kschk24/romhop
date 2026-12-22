#!/usr/bin/env bash
# Upgrade test (TASK-084.09): install the released v0.1.4, then run the new AppImage the way v0.1.4's
# updater does. Everything happens in a throwaway HOME.
# Usage: xvfb-run -a upgrade_test.sh OLD.AppImage NEW.AppImage NEW_VERSION
set -euo pipefail

old=$(readlink -f "$1")
new=$(readlink -f "$2")
version=$3

sandbox=$(mktemp -d)
export HOME="$sandbox/home" XDG_RUNTIME_DIR="$sandbox/run"
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME XDG_STATE_HOME WAYLAND_DISPLAY
mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
# No FUSE on CI runners.
export APPIMAGE_EXTRACT_AND_RUN=1
# Nor a keyring: v0.1.4 reads the token before every command and crashes without a backend.
export PYTHON_KEYRING_BACKEND=keyring.backends.null.Keyring

install_dir="$HOME/.local/lib/romhop"
launcher="$install_dir/romhop"
link="$HOME/.local/bin/romhop"
entries="$HOME/.local/share/applications"
# Only processes started from the sandbox.
trap 'pkill -f "$sandbox" || true; sleep 1; rm -rf "$sandbox"' EXIT

fail() {
    echo "upgrade test: $*" >&2
    exit 1
}

running() { pgrep -f "^$launcher\$" | sort || true; }

# Path and checksum of every file under the given folders.
manifest() { find "$@" -type f -print0 | sort -z | xargs -0 -r sha256sum; }

echo "== install v0.1.4"
# A first install copies itself, then becomes the GUI: it stays running, as during a real update.
QT_QPA_PLATFORM=offscreen "$old" >"$sandbox/old.log" 2>&1 &
for _ in $(seq 120); do
    [ -n "$(running)" ] && break
    sleep 1
done
[ -n "$(running)" ] || { cat "$sandbox/old.log"; fail "v0.1.4 did not install and start"; }
[ -d "$install_dir/_internal" ] || fail "no PyInstaller folder after installing v0.1.4"

echo "== write settings and caches"
"$launcher" config set romm_url http://romm.test
"$launcher" config set roms_root "$HOME/ROMs"
"$launcher" config set saves_dir "$HOME/saves"
data="$HOME/.local/share/romhop"
cache="$HOME/.cache/romhop"
mkdir -p "$data" "$cache/covers"
echo '{}' >"$data/mapping_cache.json"
echo '{"snes": "Super Nintendo"}' >"$data/platform_names.json"
echo 'cover' >"$cache/covers/1.png"
sleep 3 # let the old app settle
user_files() { manifest "$HOME/.config/romhop" "$data" "$cache"; }
settings_before=$(user_files)
program_before=$(manifest "$install_dir" "$entries")

echo "== a failed preflight leaves v0.1.4 installed"
if env -u DISPLAY "$new" >"$sandbox/preflight.log" 2>&1; then
    fail "installed without a display"
fi
cat "$sandbox/preflight.log"
grep -q "not installed" "$sandbox/preflight.log" || fail "no reason printed"
[ "$(manifest "$install_dir" "$entries")" = "$program_before" ] || fail "a failed preflight changed the install"
[ "$(user_files)" = "$settings_before" ] || fail "a failed preflight changed settings or caches"
[ ! -e "$install_dir.tmp" ] && [ ! -e "$install_dir.old" ] || fail "temporary folders left behind"

echo "== upgrade"
before=$(running)
# v0.1.4: no arguments, wait, and its bundled libraries may still be on the path.
status=0
LD_LIBRARY_PATH="$install_dir/_internal" timeout 120 "$new" || status=$?
[ "$status" = 0 ] || fail "the installer exited with $status"
[ -z "$(comm -13 <(echo "$before") <(running))" ] || fail "the upgrade started the app"

[ "$("$link" --version)" = "romhop $version" ] || fail "installed: $("$link" --version), expected $version"
[ ! -e "$install_dir/_internal" ] || fail "old program files left"
[ ! -e "$install_dir.tmp" ] && [ ! -e "$install_dir.old" ] || fail "temporary folders left behind"
[ "$(readlink "$link")" = "$launcher" ] || fail "link points to $(readlink "$link")"
grep -qx "Exec=$launcher" "$entries/romhop.desktop" || fail "menu entry does not start the app"
grep -qx "Exec=$launcher --uninstall" "$entries/romhop-uninstall.desktop" || fail "no uninstall entry"
[ "$(user_files)" = "$settings_before" ] || fail "the upgrade changed settings or caches"
"$link" config show | tee "$sandbox/show.log"
grep -q "http://romm.test" "$sandbox/show.log" || fail "the new version does not read the old settings"

echo "upgrade test passed"
