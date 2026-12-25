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
- **Windows:** `romhop-setup-<version>.exe`. Run it; no administrator rights needed.
  The file is not signed, so Windows may warn you: choose "More info", then "Run
  anyway". It adds a Start menu entry and the `romhop` command. To uninstall, use
  Installed apps in the Windows settings. ROMs and saves are left untouched.

Verify a download against `SHA256SUMS` on the release if you wish.

You need a reachable RomM instance and a client API token with `roms.read` and
`assets.read`/`assets.write` scope.

### Going back to v0.1.4

1. Turn off "Start on login" in Settings if you use it. v0.1.4 does not have it.
2. Quit romhop from the tray menu.
3. Download the installer from the [v0.1.4 release](../../releases/tag/v0.1.4) and run it over
   the installed version. On Linux it closes without a message: start romhop from the app menu.
4. v0.1.4 offers the update again. Turn off "Check for updates on launch" to stop that.

Your token, settings and save sync data are kept. Settings that v0.1.4 does not know are lost once
it saves its own.

v0.1.4 cannot read a folder path with a `%` in it. On Windows it also misreads letters such as
`ü` or `é` in paths. If it does not start, rename `settings.ini` and set it up again. If it shows
wrong folders, correct them in its settings. The file is in `~/.config/romhop` on Linux and in
`%LOCALAPPDATA%\romhop\romhop` on Windows.

## Setup

On first launch the desktop app runs a setup wizard: RomM URL, API token and your
local paths. It reads `retroarch.cfg` to fill in the saves and states folders, and
offers to [scan your ROMs folder](#scan-existing-games).

From the command line, `romhop setup` asks for the same things. Or set each value
yourself:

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

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the development setup, pull requests and releases.

## License

GNU Affero General Public License v3.0 (AGPL-3.0). See [LICENSE](LICENSE).

If you run a modified version as a network-accessible service, the AGPL
requires you to make the modified source available to its users.
