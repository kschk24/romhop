# Changelog

All notable changes to romhop are documented here. Format loosely follows
[Keep a Changelog](https://keepachangelog.com/); versions follow semver.

## [Unreleased]

### Added

- You can add more games while a download runs: select them and press "Download" at the bottom of the window.
- A Downloads screen, opened with "Show downloads" at the bottom of the window: see the queue with progress (also how much of a waiting game is already there), time left and a graph of the download speed over the last 5 minutes, pause and resume, drag games into the order you want (or use Alt and the arrow keys), put a game on the current download with "Move to top" or by dragging it there (you see the two games change places, and a paused queue stays paused), remove games, and try failed games again. It replaces "Cancel all" and "Details".

### Changed

- Downloads wait when RomM is not reachable instead of failing. The same goes for a rejected API token, an unusable ROMs folder and a full disk.
- A single-file download that fails because of a server error, a rejected API token or a full disk now continues where it stopped when you try again.
- A game made of several files starts over when it continues, after a pause or after "Move to top" on another game.
- After you change the RomM address, romhop asks before it downloads games that were queued with the old one.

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
