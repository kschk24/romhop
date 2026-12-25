# Changelog

All notable changes to romhop are documented here. Format loosely follows
[Keep a Changelog](https://keepachangelog.com/); versions follow semver.

## [Unreleased]

## [v0.2.0-beta.6] — 2026-12-25

### Fixed

- Clicking "Restart now" twice no longer makes an update fail. On Windows, the update now shows its progress until romhop opens again.

## [v0.2.0-beta.5] — 2026-12-25

### Added

- **`romhop setup`** is back: it asks for your RomM URL, API token and folders in the terminal.

### Changed

- **Clearer message when RomM does not answer.** romhop now says once, in plain words, that the address or API token may be wrong, and offers the setup wizard.

### Fixed

- A damaged game list file no longer blocks downloads, scans and savegame sync. Run Scan to fill it again.

## [v0.2.0-beta.4] — 2026-12-23

### Added

- **Windows version.** romhop now runs on Windows too, with tray icon, notifications and the `romhop` command. Updating from v0.1.4 keeps your settings and login.

### Changed

- **Clearer wording.** "Remove from this device…" replaces "Remove from library…", the app says "savegames" and "savestates", and the result of pulling savegames reads as a sentence.
- **Calmer Settings.** The help lines are now tooltips.
- **Easier reading.** Game descriptions and release notes use IBM Plex Sans.
- Slightly rounder corners and more even spacing.

### Fixed

- The setup wizard's last step now lists the States folder.
- The platform filter is no longer cut off in a narrow window.
- The command line help stays readable in a narrow terminal.
- Windows: uninstalling romhop no longer damages your `PATH`.

## [v0.2.0-beta.3] — 2026-12-23

### Added

- **Downloads screen.** Click the download bar at the bottom of the window to see your queue and download speed, change the order, pause, and retry failed games.

### Changed

- **Downloads wait instead of failing** when RomM cannot be reached, and continue by themselves once it is back.

### Fixed

- A server error, a full disk or a rejected API token no longer throws away a partly downloaded game.
- Uploading games no longer makes romhop forget games that were downloaded or scanned while the upload ran, so their saves keep syncing.
- romhop now tells you when your system keyring did not save the API token. The token still works until you quit.

## [v0.2.0-beta.2] — 2026-12-22

### Fixed

- Updating from v0.1.4 no longer fails when romhop was started from the downloaded AppImage file.

## [v0.2.0-beta.1] — 2026-12-22

romhop has been rewritten from scratch, with a new look. This version is for Linux only; Windows follows later.

### Added

- **Upload games to RomM**, from the app or with `romhop upload`. Your API token needs permission to add games and platforms.
- **Game details.** Description, release date, genres and more, with download, open and remove in one place.
- **Restore saves in the app.** romhop asks before replacing a local file.
- **Start on login** and optional **desktop notifications**.

### Changed

- **New design** in moss, charcoal and espresso, light and dark, fully usable by keyboard.
- **Downloads are queued**, survive a restart and continue where they stopped.
- **Faster start.** Your library appears right away.

### Fixed

- `.cue`/`.bin` games are recognized as one game when scanning.
- One missing save on the server no longer stops the others from being restored.
- A ROMs folder that cannot be written to now gives a clear message.

### Removed

- Custom theme packages and `romhop install-desktop`. The installer adds the menu entry.

## [v0.1.4] — 2026-06-17

### Added

- **Always-on diagnostic logging.** romhop now keeps a rotating log file (INFO
  level, 1 MB × 5 files) under your OS log directory with no setup required, so
  remote bug reports finally come with context. Sensitive data is redacted
  automatically: API tokens and `Authorization` headers are stripped, your RomM
  host is masked, and your home path is shortened to `~`. Use `-v`/`--verbose`
  on the CLI to raise everything to DEBUG and echo to the terminal.
- **Logging controls in Settings.** A new logging section in the GUI lets you
  toggle *Detailed logging (debug)* live, *Open log folder* in your file
  manager, and *Export logs…* to bundle the current and rotated logs into a zip
  for sharing.

### Fixed

- **Ctrl-C now exits the GUI cleanly from a terminal.** Previously a forced
  second Ctrl-C could tear down Qt mid-state and segfault. A SIGINT handler now
  schedules a graceful quit (stopping the sync worker and removing the tray
  icon).
- **Update installer is no longer run unverified.** If the release is missing
  its `SHA256SUMS`, the updater now refuses to download instead of silently
  executing an unverified installer.
- **Fixed update-worker thread leaks.** Repeated update checks or clicks could
  orphan a `QThread`, and the worker also leaked on app exit; workers are now
  stopped before reassignment and during shutdown.
- Internal code-quality cleanups in the updater and main window
  (module-level loggers, explicit type errors, signal type alignment).
