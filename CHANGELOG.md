# Changelog

All notable changes to romhop are documented here. Format loosely follows
[Keep a Changelog](https://keepachangelog.com/); versions follow semver.

## [Unreleased]

## [v0.2.0] — YYYY-MM-DD

romhop has been rewritten from scratch, with a new look. Updating from v0.1.4 keeps your settings and login.

### Added

- **Upload games to RomM**, from the app or with `romhop upload`. Your API token needs permission to add games and platforms.
- **Downloads screen.** See your queue and download speed, change the order, pause, and retry failed games.
- **Game details.** Description, release date, genres and more, with download, open and remove in one place.
- **Restore savegames in the app.** romhop asks before replacing a local file.
- **Start on login** and optional **desktop notifications**.

### Changed

- **New design** in moss, charcoal and espresso, light and dark, fully usable by keyboard.
- **Downloads survive a restart** and continue where they stopped. When RomM cannot be reached, they wait instead of failing.
- **Faster start.** Your library appears right away.
- **Clearer message when RomM does not answer**, with a button to the setup wizard.

### Fixed

- romhop now tells you when your system keyring did not save the API token.
- A damaged game list file no longer blocks downloads, scans and savegame sync. Run Scan to fill it again.
- `.cue`/`.bin` games are recognized as one game when scanning.
- One missing save on the server no longer stops the others from being restored.
- A ROMs folder that cannot be written to now gives a clear message.
- Windows: uninstalling romhop no longer damages your `PATH`.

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
