# romhop

Sync a self-hosted [RomM](https://github.com/rommapp/romm) library with a local
[ES-DE](https://es-de.org/) / [RetroArch](https://www.retroarch.com/) setup.

It does two things:

- **Download** a game from RomM into the on-disk layout ES-DE expects
  (an `.m3u` plus a per-game folder).
- **Sync** RetroArch save files and savestates back to RomM automatically
  as they change.

It is written in Rust: a command line for scripting and a desktop app
([GPUI](https://www.gpui.rs/)) for everyday use. Both share the same core.

## Install

Download from the [Releases page](../../releases).

- **Linux:** `romhop-installer-<version>-x86_64.AppImage`. Make it executable
  (`chmod +x`) and run it. It installs romhop to `~/.local/lib/romhop`, links the
  `romhop` command into `~/.local/bin` and adds a menu entry. To uninstall, use the
  "Uninstall RomHop" menu entry or run `romhop --uninstall`. ROMs and saves are
  left untouched.
- **Windows:** not available in the Rust version yet. The last Windows release is
  [v0.1.4](../../releases/tag/v0.1.4).

Verify a download against `SHA256SUMS` on the release if you wish.

You need a reachable RomM instance and a client API token with `roms.read` and
`assets.read`/`assets.write` scope.

## Setup

On first launch the desktop app runs a setup wizard: RomM URL, API token and your
local paths. It reads `retroarch.cfg` to fill in the saves and states folders, and
offers to [scan your ROMs folder](#scan-existing-games).

From the command line:

```
romhop login --url https://romm.example --token rmm_xxx
romhop config set roms_root ~/Games/Emulation
romhop config set saves_dir ~/.config/retroarch/saves
romhop config set states_dir ~/.config/retroarch/states
```

The token is stored in the OS keyring, never in a config file. Everything else
is written to `settings.ini` (run `romhop config path` to see where).

## GUI

Start romhop from the app menu, or with `romhop` / `romhop gui`.

It browses your RomM library, queues downloads, edits settings and shows sync
status in one window. Closing the window keeps save sync running in the system
tray; starting romhop again shows the existing window. Quit from the tray menu to
stop sync and exit.

The colour themes are moss, charcoal and espresso, each light and dark.

## CLI usage

Download a game by exact name or a unique substring:

```
romhop download "Sonic"
```

If the game is already in your ROMs folder, `download` skips the transfer and
just records the mapping needed for save sync.

Watch RetroArch saves/states and push changes to RomM until interrupted:

```
romhop sync
```

Restore saves/states from RomM into your local RetroArch layout:

```
romhop pull "Sonic"          # one game
romhop pull --all            # every game in the mapping cache
romhop pull --all --remote   # bulk restore, always take RomM's version
```

`pull` writes a save only when it's new or you choose it: an unchanged save is
skipped, and a differing local save prompts you (showing both dates) to keep
local or take RomM's — unless `--remote` is set. New saves are placed by your
RetroArch sort setting (per-core subfolder or flat), read from `retroarch.cfg`
during `setup`. Needs the RomM token to have `assets.read` scope.

## Scan existing games

Match games already in your ROMs folder to your RomM library and seed the
save-sync cache — no re-downloading. Run it once after pointing romhop at an
existing ES-DE library so `sync` can push saves for games you didn't download
through romhop. (The GUI exposes the same thing as a "Scan local library" button
in settings.)

```
romhop scan          # preview matches, then confirm
romhop scan --yes    # write mappings without prompting
```

Matching is exact (whitespace- and case-insensitive) and scoped per platform, so
revision/region variants like `(Rev 1)` stay distinct and same-named games on
different systems aren't confused. When two systems do share a save basename,
`sync` disambiguates by the RetroArch core folder; map an unknown core with
`romhop config set-core "<core folder>" <es-de-dir>`.

Scanning needs no extra token scope (`roms.read`, which you already have).

## Upload local games

Push games that exist on disk but aren't yet in RomM up to your library. Upload
finds your local *unmatched* games — those under `roms_root` with no corresponding
RomM entry — and lets you select which ones to send. (The GUI exposes the same
action as an **"Upload local games"** button in Settings, alongside Scan.)

```
romhop upload                      # interactive checklist of all unmatched games
romhop upload zelda mario          # filter by name (substring match, multiple OK)
romhop upload --platform gc        # filter to one ES-DE system dir (repeatable)
romhop upload --yes                # non-interactive: upload all resolvable, no prompt
```

The interactive picker sorts games by ES-DE system dir and defaults to nothing
checked; press `→` to select all. If a game's platform doesn't exist in RomM
yet, romhop offers to create it before uploading.

If a previous upload was killed mid-batch, romhop cleans up any orphaned
in-progress uploads on the server automatically before starting the next one.

Uploading (and creating missing platforms) requires `roms.write` and
`platforms.write` scope on the API token; discovering unmatched games only needs
`roms.read`.

## Configuration

```
romhop config show                  # print current settings (ini)
romhop config set <key> <value>     # romm_url, roms_root, saves_dir, states_dir,
                                    # sort_saves_by_core, sort_states_by_core,
                                    # sync_enabled, sync_delay_seconds,
                                    # download_rate_limit_kbps, theme_mode, theme, ...
romhop config set-platform <slug> <es-de-dir>   # override platform -> ES-DE system dir mapping
romhop config set-core <core-folder> <es-de-dir> # map a RetroArch core folder -> ES-DE system dir
```

`sync_delay_seconds` is the debounce window before a changed save is uploaded
(default 8).

## Development

Needs a current stable Rust toolchain. On Linux also the system libraries listed
under "Install system libs" in [`.github/workflows/rust.yml`](.github/workflows/rust.yml).

```
cargo run -p romhop -- gui --fake    # the app with fake data
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

The tests need no network and no live server.

## Releasing (maintainers)

Releases are built and published by the `package` GitHub Actions workflow
(`.github/workflows/package.yml`). It builds the Rust app on Ubuntu 22.04 (glibc 2.35)
and publishes one installer AppImage plus `SHA256SUMS`, with the matching
`CHANGELOG.md` section as release notes. Linux only until the Windows installer
exists. CI also attaches a build-provenance attestation (verifiable with
`gh attestation verify`) — no signing keys or secrets required.

The tag must be `v` + the version in `Cargo.toml`, and `CHANGELOG.md` needs a
`## [vX.Y.Z]` section for it, or the build fails.

### Stable release

Bump `version` under `[workspace.package]` in `Cargo.toml` (run `cargo check` so
`Cargo.lock` follows), rename `## [Unreleased]` in `CHANGELOG.md` to the version,
commit both, then push a **clean** version tag (no hyphens):

```
git tag v0.2.0
git push origin v0.2.0
```

CI marks the GitHub Release as **stable** (not prerelease). All installed copies
with auto-update on will see this release on next launch.

### Pre-release / release-candidate

Use a **hyphenated** tag:

```
git tag v0.2.0-beta.1
git push origin v0.2.0-beta.1
```

CI marks the release `prerelease: true`. Users who have enabled
**"Include experimental pre-release updates"** in Settings will see it; stable
users will not. When the final `v0.2.0` tag ships, experimental users roll forward
automatically (`0.2.0-beta.1 < 0.2.0`).

### Dry run

Trigger the workflow manually (`workflow_dispatch`) to build and upload artifacts
**without** publishing a Release — useful for testing a build.

Only a maintainer should bump the version and push a tag; don't tag from a
feature branch you don't intend to release.

### Release smoke checklist

After a tagged build publishes, verify on Linux:

**Fresh install**

- **Linux:** `chmod +x` the AppImage → run it → menu entry appears → menu entry launches
  the installed copy → re-running the AppImage reinstalls over it without starting the app.

**Auto-update (stable)**

1. Install the **previous** stable release.
2. Publish the **new** release tag. Wait for CI to finish.
3. Launch the installed app. The banner `vX.Y.Z available [Update] [Later]`
   should appear within seconds.
4. Click **Update**. The progress bar fills while the new installer downloads.
5. **Restart now** installs and reopens the app; after **Later** it installs on the next
   full quit.
6. Confirm `romhop --version` shows the new version.

**Auto-update (experimental / pre-release)**

1. Toggle **"Include experimental pre-release updates"** on in Settings, Save.
2. Repeat the update smoke with a `-rc` tag. The banner should appear for the
   pre-release version. Stable-channel users should see nothing.

**Troubleshooting**

| Symptom | Likely cause | Action |
|---|---|---|
| Banner never appears | Not an installed copy, install dir not writable, or `auto_update_check` off | Settings → "Check for updates" manually; verify the app runs from `~/.local/lib/romhop` |
| Banner appears but "No update" | Version in tag == installed version | Check the `Cargo.toml` version was bumped before tagging |
| `the downloaded installer changed; not running it` | Cached installer was altered | Check for updates again |
| `the installer failed (...)` | Installer or its preflight failed | Check installer log on disk; keep current install intact |
| Update on Linux leaves old version | Bootstrap not extracting | Ensure `--appimage-bootstrap` completes (check for FUSE errors) |
| GitHub rate-limit (403) | > 60 API calls/hour per IP | Back off automatically; retry next launch |

## License

GNU Affero General Public License v3.0 (AGPL-3.0). See [LICENSE](LICENSE).

If you run a modified version as a network-accessible service, the AGPL
requires you to make the modified source available to its users.
