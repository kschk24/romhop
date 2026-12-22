# Changelog

All notable changes to romhop are documented here. Format loosely follows
[Keep a Changelog](https://keepachangelog.com/); versions follow semver.

## [Unreleased]

romhop is rebuilt from the ground up, with a new look. This version is for Linux only; Windows follows later.

### Added

- **Upload games to RomM.** Send local games that RomM does not have yet, from the app or with `romhop upload`. Your API token needs permission to add games and platforms.
- **Game details.** Select a game to see its description, release date, genres and more, and to download, remove or open it.
- **Remove from library.** Delete a downloaded game, with its saves if you like. Games that exist only on your computer need an extra confirmation.
- **Get your saves back in the app.** Pull saves and savestates for the games you select. romhop asks before replacing a local file.
- **Sorting and more filters.** Sort by name, date added, size or release year, and filter by region and language.
- **Activity log and notifications.** See what was synced or downloaded, and turn on desktop notifications if you want them.
- **Start on login**, hidden in the tray.
- **Tray menu** with shortcuts to your library, settings and activity, and to start or stop sync.
- **Connection indicator** showing whether RomM can be reached.
- **Check for updates** button in Settings.
- **What's new.** See what changed after each update.

### Changed

- **New design** with three color themes (moss, charcoal and espresso), each light and dark, following your system.
- **Everything works by keyboard.**
- **Downloads are queued.** Add games while others download. The queue survives a restart, and an interrupted download continues where it stopped.
- **Faster start.** Your library appears right away and refreshes in the background.
- The ROMs folder is filled in from ES-DE during setup.
- `romhop download` accepts several games at once.

### Fixed

- Multi-disc and `.cue`/`.bin` games are recognized as one game when scanning.
- One save missing on the server no longer stops the rest from being restored.
- A ROMs folder that cannot be written to now gives a clear message.
- A stalled download or upload now stops with an error instead of hanging.

### Removed

- Custom theme packages (`.romhop-theme`).
- The `romhop setup` and `romhop install-desktop` commands. Use the setup wizard in the app; the installer adds the menu entry.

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
