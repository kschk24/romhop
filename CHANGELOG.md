# Changelog

All notable changes to romhop are documented here. Format loosely follows
[Keep a Changelog](https://keepachangelog.com/); versions follow semver.

## [Unreleased]

### Added

- Rust GUI: Settings has a Check for updates button; an update shows the banner (even after Later), up to date or a failed check shows a toast (TASK-072.30).
- Sync watcher restarts automatically when the saves/states folder or a sort-by-core setting changes while sync runs, and logs it to the activity feed.
- Rust GUI desktop notifications now fire while the window is closed to the tray (focus is read when the event arrives), and the first close-to-tray shows a one-time "Still running" hint.
- Start on login now writes `romhop gui --tray` (same as the Python app) and `romhop gui --tray` starts hidden behind the tray icon (window shown anyway when no tray exists). Saving Settings registers or removes the autostart entry when the checkbox changed; a failure is logged to the activity feed, never blocks saving.
- Update banner: the Update click is blocked with a hint while downloads run; "Queue update" adds an update barrier to the download queue and the update installs when the downloads ahead finish.
- Upload dialog progress reads `Zelda (2/5) · 1.5 MB / 3.0 MB · 50%` (position and human sizes) instead of a bare percentage (TASK-072.14 #8).
- Scan dialog logic: unmatched picker with shift-range selection and select all, collisions in headline and section, `Uploading <name> (i/n)\u2026` progress with per-item log.
- Scan dialog: unmatched picker with select all and shift-range, Upload selected with progress and log, collisions line (TASK-072.14 #8)
- Gallery sort control logic (Name A-Z/Z-A, Recently added, File size, Release year; unknown last) and regions/languages filter chips values (`available_*`). Default order is now Name A-Z, not library order.
- Rust GUI gallery: Sort button cycles Name A-Z/Z-A, Recently added, File size, Release year; Region/Language chip rows filter the library; an animated banner shows `Loading library…` / `Scan running…` instead of the stale not-configured text; the gallery emits `Busy` around loads and `LibraryFailed` on error (lamp re-checks).
- Rust GUI pull (`start_pull`) now runs on GPUI's background executor instead of a bare `std::thread`.
- dedup-settings: Settings form text now comes from core `config::render_field` (made public together with `expanduser`) instead of a copy in the view-model.
- detail-panel: GUI detail panel shows the platform display name, collapses long descriptions to 10 lines (Show more/less), pins the action buttons below a scrolling body and offers Remove from library for downloaded games.
- Connection lamp logic: state-to-color mapping, host + last-error tooltip, visible-and-idle poll rule and activity line only on color change.
- lamp-view: Rust GUI bottom bar shows a RomM connection lamp with host and last error; it re-checks at startup, after settings save, on library load failure and every 60 s while the window is visible (paused while hidden in the tray, one re-check on show). Click opens Settings; state changes go to the activity log.
- esde-core: `romhop_core::esde_cfg::detect_rom_dir` reads the ROMs folder from ES-DE's `es_settings.xml` (empty value -> `~/ROMs`, `%ESPATH%`/`~` expanded, legacy `~/.emulationstation` fallback, `None` without ES-DE).
- Rust GUI wizard: the ROMs folder is pre-filled from ES-DE's settings while unset (never overwrites a typed or saved value); startup and the Detect button both go through the wizard view-model (`apply_detect_if_unset`, `apply_detect`, `apply_esde_roms_root`).
- Gallery busy-state selection logic (scanning > loading > not configured > error > loaded) with `Scan running…` / `Loading library…` labels.
- busy-view: Rust GUI `widgets::busy::busy_indicator`: label plus three dots with a looping opacity wave, used for the gallery Loading / Scanning states.
- Tray menu and tooltip text built in `romhop-ui-model` (`vm::tray`): Library/Settings/Activity/Start-Stop sync/Quit entries and download plus sync status.
- Linux tray menu now offers Library, Settings, Activity, Start/Stop sync and Quit, and shows a hover tooltip with download and sync status.
- thumb-cache: GUI persists downscaled cover thumbnails as lossless WebP (`~/.cache/romhop/thumbs`, replaced when the cover url changes) and budgets the in-memory cover cache by bytes, so revisiting a platform no longer re-decodes covers.
- `romhop --help` on a terminal draws the frog art (copied from the Python app) in a left gutter beside the help text; piped output and `NO_COLOR` stay plain (TASK-070; subcommand help follows in TASK-072.31).
- remove-core: `romhop_core::remove_local::remove_local` deletes a game's ROM files/folder + `.m3u` and its mapping-cache entry, optionally its saves and savestates; failures are collected, never fatal.
- Real `LibraryService::remove_local` runs core `remove_local` per rom against the mapping cache (saved once at the end) and sums files/saves removed; per-game failures are collected as errors, not fatal (TASK-074).
- remove-vm: Remove dialog logic: Simple/Strong confirm tiers (local-only games need the "cannot be undone" checkbox), title, red local-only list, opt-in save deletion, result line listing errors.
- remove-dialog: GUI "Remove from local library" dialog: single confirm for games on the server, an extra "I understand this cannot be undone" checkbox for local-only games (listed in red), opt-in deletion of saves and savestates (off by default), errors shown in the dialog.
- Core persistent download queue (JSON, atomic save, update barrier item) for resumable downloads.
- Single-file rom downloads resume after a dropped connection: `.part` + `.part.json` sidecar (size, ETag/Last-Modified), `Range` + `If-Range`; bundles, non-206 answers and stale validators restart from zero.
- Real `DownloadService` runs the persisted download queue: `enqueue`/`enqueue_update`/`clear_queue`/`run_queue` over core `DownloadQueue` (`download_queue.json` next to the mapping cache). The runner re-resolves queued ids against RomM, removes each item as it settles, stops at an update barrier (`UpdateBarrierReached`), and a queue inherited from a previous run reports `Restored` for auto-resume.
- Rust GUI download bar: "N queued" count, Cancel all (stops the batch and drops the queue), "Remove (N)" for selected downloaded games, resumes a persisted queue at startup with a "Resumed N queued downloads" toast.

- **Rust GUI, phase 2 (TASK-072): GPUI screens.** New crates `romhop-ui-model` (gpui-free service traits per domain, typed events, in-memory fakes, per-screen view-models) and `romhop-gui` (GPUI shell with Library / Settings / Activity routes, dialog host, light/dark theme tokens following the system scheme, tray with close-to-tray, single-instance lock, `Platform` trait with a Linux implementation and a Windows stub). Screens: virtualized cover gallery with filters, platform pill, downloaded ribbon and cross-platform selection; off-thread cover downscaling with a bounded cache; download bar with speed and cancel; detail panel; schema-generated settings with masked token field and live apply; sync indicator and toggle; pull conflict, upload and scan result dialogs; 3-page setup wizard; toasts, activity log and opt-in desktop notifications; update banner and autostart. `romhop gui` starts it (Linux only). CI runs a window smoke test under Xvfb.

- **Rust GUI: core-backed services (TASK-072.14).** `romhop gui` now runs on real services instead of fakes: settings read/written at the real config path (token only in the keyring), live connection test, paginated library with on-disk cover cache and detail metadata, streamed downloads with live rate limit, progress and cancel, save sync watcher, pull with conflict prompts, upload, scan, and RetroArch detection for the wizard (new `romhop_core::retroarch_cfg`). Settings are re-read on every operation, so saves and token changes apply without a restart. `romhop gui --fake` keeps the in-memory fakes.

- **Rust rewrite, phase 1 items 5–7: `sync`, `pull`, `upload`.** The Rust CLI gains `romhop sync` (watch saves/states with debounce and a startup reconciliation pass), `romhop pull` (conflict prompt, `.state*` routed to states_dir, 404 orphans counted as missing), `romhop upload` and `scan --upload-unmatched` (chunked upload, crash-safe `upload_session.json`, Socket.IO quick scan with fallback seeding). Same CLI names, options, exit codes and JSON schemas as the Python app.

- **Rust rewrite, phase 2 parity fixes (TASK-071).** `romhop sync` handles Ctrl-C: it finishes the current upload, then prints `Aborted!` and exits 1. `romhop pull` prints conflict times in local time. `romhop upload` shows a checkbox picker on a terminal (nothing pre-checked; empty selection uploads nothing). Interrupted-upload recovery counts only cancels the server confirmed. `upload_session.json` is written like Python's `json.dumps` (one line, ASCII-escaped). New tests cover the Socket.IO scan-success path and sync startup without save/state dirs.

- **Gallery tiles show the game name only on hover, over a darkened cover.** The name row beneath each cover is gone; tiles are now cover-only. Hovering a tile dims the whole cover and reveals the title centred over it (Steam/console-launcher style). The selection checkbox moved inside the cover at the bottom-left — shown on hover while unchecked, always visible once checked — and the platform pill moved to the bottom-right. The DOWNLOADED banner and platform pill stay visible at all times.

- **GUI Upload dialog — standalone "Upload local games to RomM" button (TASK-057.03).** Settings gains an "Upload local games to RomM" button alongside Scan (disabled when `roms_root` unset). Clicking it runs the match off-thread (discovery-only — no cache seeding) then opens a new `UploadDialog` populated from `discover_uploadable`. The dialog has a platform-filter dropdown, sort dropdown (Platform / Name), select-all/none buttons, and per-game checkboxes (unchecked by default). `missing_platform` rows show an inline "Create platform" button that creates the platform and enables the checkbox; `unresolvable` rows are disabled with a tooltip. Upload runs via the existing `UploadWorker`/`run_upload_batch` plumbing. The interrupted-upload recovery message now mentions "upload" as an alternative to re-running scan.

- **`romhop upload` standalone command (TASK-057.02).** New top-level `upload` command mirrors `download`: variadic name arguments do substring match against local unmatched game names, `--platform` (repeatable, case-insensitive) filters by ES-DE system dir, `--yes/-y` skips all interactive prompts. Runs the RomM match internally (discovery-only — no cache seeding for matched games; only uploaded games are seeded via `run_upload_batch`). Interactive InquirerPy checkbox picker groups entries by system dir, with `ctrl+a` select-all and default-unchecked; falls back to all-or-confirm when InquirerPy is unavailable or stdin is non-TTY. Full parity with the scan-path upload: missing-platform create offer, unresolvable-with-reason display, and `upload_session.recover()` on entry (broadened interrupted-upload message mentions `upload` as an alternative to re-running `scan`).

- **`discover_uploadable` Qt-free core seam extracted from CLI (TASK-057.01).** The categorization logic (resolvable / missing_platform / unresolvable) that was inline in `cli._run_upload_unmatched` now lives in `upload.discover_uploadable(local_games, romm_platforms, overrides) -> UploadCandidates`. `_run_upload_unmatched` is refactored to call it; behavior is unchanged. Both the future standalone `upload` command and the GUI upload dialog will share this seam.

- **`romhop download` accepts multiple names and uses InquirerPy for ambiguous matches (TASK-043).** `download` now takes one or more name arguments and downloads them as a single sequential batch (mirroring the GUI). For each term, an exact or unique substring match feeds the batch directly; an ambiguous term opens an InquirerPy checkbox multi-select when stdin is a tty (no picker in non-interactive mode — exits 2 unchanged). Batch continues past network/HTTP failures; a summary line (`Downloaded N, skipped M (already local), failed K`) is printed at the end and the exit code is 1 if any game failed, 0 otherwise. `romhop pull` gains the same ambiguous-match multi-select for tty sessions; `--all` and non-tty exit-2 behavior unchanged. (`TASK-043`)

- **Start on login (autostart) toggle (TASK-016).** A new "Start on login" checkbox in Settings → Behavior registers romhop to auto-launch at boot, starting hidden in the system tray (`--tray`). New Qt-free `gui/autostart.py` writes an XDG `~/.config/autostart/romhop.desktop` entry on Linux and an `HKCU\…\Run` registry value on Windows; the autostart command is the frozen executable (or the pip `romhop-gui` launcher) plus `--tray`. The flag is a normal `start_on_login` setting (ini is the source of truth, like `sync_enabled`); the OS entry is registered/unregistered on save (best-effort — a registry/file failure logs a warning and never breaks saving). Launching with `--tray` keeps the window hidden behind the tray icon when configured, falling back to showing the window if no tray is available or a startup library load fails. (`TASK-016`)
- **`FieldSpec` gains `choice` type + `options` tuple; `Settings.theme_mode` added (TASK-050).** `FieldSpec` now has an `options: tuple[str, ...]` field (default empty) for enumerated choices. `coerce_value` handles `'choice'` by returning the raw string. `Settings.theme_mode` defaults to `'system'` and round-trips via the ini; the old free-text `theme` SCHEMA entry is replaced by a `choice` field with options `(system, light, dark)`. The `theme` dataclass attr is retained as a reserved field but is no longer persisted.

- **`theme.resolve_scheme` and `scheme_theme_dir` helpers (TASK-051).** `resolve_scheme(mode, app)` converts a `theme_mode` string to `'light'` or `'dark'`: forced modes pass through; `'system'` reads `QStyleHints.colorScheme()` (Unknown → dark). `scheme_theme_dir(scheme)` maps the resolved scheme to the correct bundled theme directory (`themes/light` or `themes/default`).

- **Bundled light theme and shared dialog/wizard QSS rules (TASK-052).** A new `themes/light/` bundle ships with a light-palette `tokens.json`. `base.qss` gains explicit `QDialog`, `QWizard` / `QFrame` child, and `QDialogButtonBox` background rules so dialogs and wizards inherit the active theme palette on all platforms.

- **Settings view renders `choice` fields as `QComboBox` (TASK-054).** `_make_widget` now detects `FieldSpec.type == 'choice'` and builds a `QComboBox` populated from `FieldSpec.options`; `_populate` selects the current value by string; `_read_widget` returns `currentText()`. The theme-mode row in Settings now shows a drop-down (System / Light / Dark) instead of a free-text field.

- **Upload unmatched local games to RomM (TASK-014).** Scan's Unmatched report becomes an action: GUI `ScanResultDialog` gains per-row checkboxes and an "Upload selected" button; CLI `romhop scan --upload-unmatched` adds an InquirerPy interactive checklist (falls back to a prompt when not on a TTY). Each game's ES-DE system dir is resolved to a RomM platform (inverted from `platform_map`); missing platforms are offered for auto-creation (user confirms before any POST). Uploads stream each real rom file as a bare leaf via the chunked flow (`.m3u`/`.txt` artifacts excluded). After upload, a Socket.IO quick scan materialises the files; on connect failure, a basic mapping entry is seeded and the user is told to scan in RomM. A `RomAlreadyExists` 400 from upload/start becomes a skip, not an error. The scan timeout is configurable via a new `scan_timeout_seconds` setting (default 120 s). New `UploadWorker` mirrors `DownloadWorker` (per-item progress, error, cancel, continue-on-error). New `InquirerPy` runtime dependency.

- **`RommClient` gains upload, platform-create, and scan-trigger capability (TASK-044).** `upload_rom` streams a rom file from disk via the chunked `start→PUT→complete` flow (no whole-file RAM), surfaces a `RomAlreadyExists` dedup signal on 400, and accepts a `stop_event` for cancellation. `create_platform` existence-checks before posting so no duplicate platforms are created. `trigger_scan` connects to RomM's Socket.IO endpoint (`/ws/socket.io`) and emits a platform-scoped quick scan, raising `ScanConnectError` on failure so callers can fall back to a hand-off. `find_roms_by_fs_names` locates materialized roms client-side after a scan. All write operations raise `InsufficientScopeError` on HTTP 403 naming the missing scope. Added `python-socketio[client]` dependency.

- **`local_index` is now disc-aware: flat `.cue`+`.bin` and `.m3u`+`.cue`+`.bin` layouts coalesce into one `LocalGame`.** Previously a flat single-disc PS1 game split into a `.cue` "game" plus orphan `.bin` "games" in the scan Unmatched report. `local_index` now parses `.cue` sheets for their referenced track files and `.m3u` playlists for their disc descriptors, coalescing the descriptor and all referenced files into a single `LocalGame`. Missing referenced files emit a warning rather than crashing. The coalesced `file_names` field carries every real rom file (`.cue`+`.bin`), excluding ES-DE artifacts (`.m3u`, `.txt`). (`TASK-045`)

- **Bulk "Pull saves" button in the GUI.** The library bottom bar now has a Pull
  button that restores saves/states for every selected game in one pass (off the
  UI thread), streaming the same per-file conflict prompt the CLI uses so local
  files are never overwritten without confirmation. (`TASK-008`)

- **Upload UX polish: `romhop scan` offers to upload + GUI shows a real upload progress bar (TASK-046).** Plain `romhop scan` (no `--upload-unmatched`) now prompts *"Upload N unmatched game(s) to RomM now?"* when run on a TTY and runs the existing upload flow on confirmation; `--upload-unmatched` stays as the non-interactive override and `--yes`/non-TTY never upload silently. The GUI `ScanResultDialog` upload bar is now determinate like the download bar: `upload_game` reports bytes cumulatively across all of a game's files plus a fixed total, `UploadWorker.item_progress` carries `(sent, total, speed)`, and the dialog renders a permille fill with a `name (i/n) · sent/total · rate` label (falling back to indeterminate when the total is unknown). (`TASK-046`)

- **Crash-safe upload sessions: orphan cleanup + interrupted-upload heads-up (TASK-048).** A hard kill mid-upload previously left orphan `upload_id`s staged on the RomM server and no record of the in-progress batch. New `upload_session.py` persists `{in_progress, active_uploads:[{upload_id, platform_id}]}` to `user_data_dir()/upload_session.json`. `RommClient.upload_rom` gains `on_session_start(upload_id)` / `on_session_end(upload_id)` callbacks (pure transport — no import of `upload_session`). `upload.py` exposes a new `run_upload_batch` that owns the session lifecycle: `set_in_progress` at batch start, bracket each file via the callbacks (add/remove the upload_id), `clear` on clean finish. `upload_session.recover(client)` reaps orphans via POST `.../cancel` (idempotent, 404-tolerant), reports whether the dirty flag was set, and clears the file. GUI calls `recover` at startup and emits an activity event if dirty; CLI calls it at the start of `scan`. `ScanResultDialog` no longer labels a cancelled batch "Upload complete" — a graceful cancel now shows "Cancelled" and logs "batch cancelled, N not uploaded". Known limitation: concurrent CLI `--upload-unmatched` + GUI = two writers; last-writer-wins; documented in the ticket.
- Rust GUI: gallery tiles slide to their new place when search, platform, filters, sort or the detail panel change the layout, and the detail panel slides in when it opens. Off when the desktop asks for reduced motion (TASK-075).

### Fixed
- Rust GUI: the tray menu has all entries right after launch, not only Library and Quit until sync changed state (TASK-080).
- `romhop scan` with a ROMs folder that is not usable (a file, or not writable) reports the problem and exits 1 instead of finding no local games. The check now lives in the core scan, shared with the GUI (TASK-076.08).
- Rust GUI: the "Downloaded" badge uses the olive of the stripes.
- Rust GUI: the scrollbar of a long filter menu no longer covers the counts.
- Rust GUI: the maximize button shows a diamond (restore) while the window is maximized.
- Rust GUI: the library appears at once from the last launch and refreshes in the background; a refresh keeps the selection, and a failed one keeps the list. Fetching the library takes about half as long (TASK-081).
- Rust GUI: downloads interrupted by quitting resume at the next start; cancelled ones do not. A setup error (e.g. a bad ROMs folder) keeps them queued and shows the failure. Cancel drops only the game being downloaded and the queue moves on (Cancel all drops everything); a queued update is an entry like any other and starts when the queue reaches it (TASK-082).
- Rust GUI: resumed downloads start at launch without first fetching the whole library, and the footer shows them at once.
- Rust GUI: "Clear selection" is always visible again, greyed out while nothing is selected.
- Rust GUI tray: "Stop sync" / "Start sync" did nothing (nobody handled `SyncToggleRequested`); the sync indicator now toggles sync from the tray menu.
- Rust GUI tray (Linux): the AppIndicator backend has no tooltips, so download progress and sync state now show as a disabled first line in the tray menu; the tray icon colour, menu and that line follow the sync indicator (Stop/Off now turns the icon grey).

- Rust GUI: the gallery's cover loader uses the byte-budgeted memory cache (384 MiB) together with the on-disk WebP thumbnail cache (TASK-072.32).
- Rust GUI: the connection lamp pauses polling while the window is hidden in the tray and re-checks once when it is shown again, driven by real window show/close events instead of a 1 Hz repaint tick (TASK-072.29).
- Download queue: a queued game that vanished from the server is dropped once and counted failed once, even when it sat behind other items; the queue run loop now lives in romhop-core (TASK-072.27).
- Rust GUI: Remove updates the gallery ribbon and detail panel at once, and reports only the games actually removed.
- Rust GUI: scan dialog shows upload byte progress; connection lamp logs only real state changes; a queued update that survives a restart re-checks and installs at the barrier; Settings save no longer causes a spurious sync restart.
- Rust download: a server answering a resume at the wrong offset now discards the stale `.part` instead of repeating the error.
- **Rust: covers failed with "http: invalid uri character".** RomM cover paths such as `path_cover_small` (`...small.png?ts=2025-06-01 12:34:56.123456`) contain raw spaces and non-ASCII characters, which the HTTP client rejects. Request urls built from server-provided paths are now percent-encoded (existing `%XX` escapes are kept).

- **Rust GUI: tray "Show window" no longer panics.** It ran inside the shell's own update and re-entered it (`cannot update Shell while it is already being updated`); it is now deferred until the update ends.

- **Rust GUI: covers load with real services.** Covers were fetched as RomM base URL plus `url_cover`, which breaks when RomM returns an absolute third-party (IGDB) url. Absolute and protocol-relative urls are now fetched as is (without the RomM token), RomM's own `path_cover_small` is preferred, and the first cover failure is logged once to Activity.

- **Rust GUI: gallery can clear its selection.** New "Select all" and "Clear selection" buttons; clearing drops the selection across all platforms.

- **Rust GUI: toasts wrap and stay dismissable; unconfigured gallery shows setup actions.** Toast position was applied twice and long messages pushed the close button out of the box. Without a RomM URL or token the gallery now shows "Not connected to RomM yet." with Run setup wizard / Open Settings instead of an error toast; real load errors get a Retry button.
- **Rust GUI: Tab / Shift-Tab move focus between text fields; wizard Next runs the connection test.** Wizard, settings and every other dialog with inputs follow gpui tab stops. Next on an untested connection starts the test, advances on success and shows the error inline on failure; the result line reads `Connected to <host>`.
- **Rust: GUI download skips already-local games like the CLI.** The GUI re-downloaded and overwrote games already in the ES-DE layout. Downloads, uploads (platform creation, session file path) and the save watcher are now single operations in `romhop-core` (`download::download_batch`, `upload_flow`, `sync_watch::watch_saves`) that the CLI and GUI both call and only render. Already-local games are mapped for save sync and reported as skipped in the download bar.

- **Rust GUI manual-smoke fixes (TASK-072.15).** The gallery sizes its columns from the space left of the detail panel and no longer draws under it; the panel takes no space until a game is focused. The first frame follows the system theme and OS appearance changes re-theme live. The sync toggle shows the status (`Sync: off` / `watching` / `error`) instead of repeating it in a label. The Downloaded ribbon moved to the bottom of the cover so it never overlaps the platform pill. *Open containing folder* reports a missing folder or a failing `xdg-open` in Activity. Settings keeps its action bar pinned below a scrolling form. The upload dialog and setup wizard use real checkboxes, and the upload list supports Shift-click ranges (shared `RangeSelection` with the gallery). The wizard logs `Connected to <host>` and the sync toggle logs `Sync turned on/off` in Activity.

- **GUI Upload dialog platform filter now actually hides filtered-out rows (TASK-063).** `_refresh_rows` rebuilt the list by `takeAt`-ing every item out of the layout, but `takeAt` only detaches the layout item — the container widget stays parented to the scroll area and keeps painting. So switching the platform filter (e.g. from `retroarchCores` to `ps2`) left the old rows on screen and looked like the selection never changed. Each removed container is now `hide()`-d, and each re-added one `show()`-n.

- **Long game titles no longer overlap the cover art in the gallery grid.** Tile name labels had word-wrap enabled but no height bound, so a long title's wrapped height overflowed the fixed-height cell and squeezed the fixed-height cover above it — painting the name on top of the art. The name row is now capped at `NAME_LINES` (2) lines (`setFixedHeight` from font line-spacing); longer titles clip and show the full name on hover via a tooltip.

- **Settings Save now shows a brief toast confirmation (TASK-041).** `_on_settings_saved` in `MainWindow` now posts an `ActivityEvent(SETTINGS_SAVED, "Settings saved")` through `_activity_hub`, which routes it to `ToastManager` as an info-style toast. `ActivityKind.SETTINGS_SAVED` was added to the enum; no new UI widgets introduced.

- **Download progress bar now renders in the frozen Windows build (TASK-005).** `base.qss` had no `QProgressBar` rule, so the bar relied on the native Qt style's default painting — invisible against the dark bottom bar when the frozen build falls back to a different style than source runs use. Added explicit token-colored `QProgressBar` / `QProgressBar::chunk` rules to the shared `base.qss` so every theme renders a visible bar regardless of the active Qt style.

- **Download status label no longer clips the game name in the frozen Windows build (TASK-005).** The bottom-bar `progress_label` had no size policy or alignment, so the frozen build's differing font metrics under-allocated its width and clipped the leading characters (e.g. "nimal Crossing"). It now uses `AlignLeft | AlignVCenter` and a `Minimum` horizontal size policy so the allocation is deterministic and the full name shows.

- **Setup wizard chrome now matches dark theme on Windows (TASK-006).** `SetupWizard.__init__` now explicitly sets `QWizard.WizardStyle.ClassicStyle`. On Windows the default is Aero/Modern style, which draws native header/footer bands that ignore application QSS and render light against the dark body. Forcing ClassicStyle makes those bands plain QWidgets styled by `base.qss`. No banner/watermark pixmaps are set, so no visual content is lost. The underlying root cause — the OS/frozen-build color scheme not being forced at app startup — is now fixed by `apply_theme` calling `QApplication.setColorScheme` (TASK-053/TASK-055); `ClassicStyle` is retained for style consistency.

- **Unusable ROMs folder now fails with a clear message, not a raw traceback (TASK-001).** A `roms_root` pointing at an unwritable or nonexistent path (e.g. `/home/Games/Emulator`) made `download_rom`'s `mkdir(parents=True)` raise `PermissionError: [Errno 13]` and dump a Rich traceback in the CLI / fail silently in the GUI worker. New `config.roms_root_problem()` walks to the nearest existing ancestor and checks it is a writable directory; `download_rom` pre-checks it and raises the new `RomsRootError` with an actionable message ("…is not writable — pick a folder you own"). The CLI `download` command surfaces that message and exits 1 (no traceback); the GUI routes it through `friendly_download_error` into the UI. The setup wizard blocks Finish and the settings dialog warns when the chosen ROMs folder isn't usable. (`TASK-001`)

- **Upload no longer crawls at ~1 MB/s (TASK-047).** The chunked upload sends each chunk as a synchronous PUT and waits the full server round-trip before the next, so throughput was capped at roughly one chunk per round-trip — with the old 1 MiB chunk that meant ~1.0 MB/s regardless of available bandwidth. The default chunk size is now 8 MiB (8× fewer round-trips) and is configurable via a new `upload_chunk_size_mb` setting, wired through `upload_game` → `RommClient.upload_rom`. Lower it if a strict reverse proxy rejects large request bodies. (`TASK-047`)

- **Installer download no longer buffers the full asset in RAM.** `update.py` previously accumulated all 65536-byte chunks into a list before writing to disk, holding a full AppImage/exe in memory. Chunks are now written directly to the `.part` temp file as they arrive, and the SHA-256 digest is computed incrementally during the same pass — eliminating both the in-memory accumulation and the post-write `path.read_bytes()` re-load that doubled peak RAM use. (`TASK-024`)

- **Windows "Installed Apps" now shows "RomHop", not "RomHop version …".** Inno
  was defaulting the uninstall display name to the product name plus the build
  version (which was the raw git ref, e.g. a branch slug like
  *packaging-freeze-installers*). The installer now pins the display name to
  `RomHop`, and the version is reported separately as a clean semver — tag
  builds strip the leading `v`, manual builds use the package `__version__` with
  a `-dev` suffix.

- **`romhop --help` now uses full terminal width on Windows.** Rich's `console.width` returned 80 in the PyInstaller `.exe` even on wider terminals; switched to `shutil.get_terminal_size()` which queries the OS directly, so the frog/body layout fills the real terminal width.

- **Game detail panel now hides when switching to Settings or Activity Log (TASK-042).** Previously the panel remained visible behind other screens when a tile was selected before navigating away. `show_settings` and `show_activity_log` now call `detail_panel.hide()`; returning to the library restores the panel only when a rom is already loaded. A new `DetailPanel.has_rom` property exposes the selection state cleanly.
- Rust core: names from the RomM server can no longer write outside the configured folders. Download rejects an unsafe system or file name, pull skips and reports an item with an unsafe file name or emulator (TASK-085.01).
- Settings are no longer lost when `settings.ini` cannot be read: on Windows an ANSI code page file (as written by the Python app) loads with non-ASCII paths intact, anything still unreadable is copied to `settings.ini.bak` before defaults are used, and a leading `~` in the ROMs, saves and states paths is expanded.
- Removing a game with delete saves no longer deletes the saves of a same-named game on another system: a save in a known core folder is deleted only if that core maps to the game's system, elsewhere it is kept when another cached game shares the name, and the result line says how many were kept.
- Network waits are bounded: a download or upload that moves no data for 60 s fails instead of hanging (partial downloads resume later), finishing a large upload may take up to 30 minutes, an upload RomM never confirmed is looked up there instead of being cancelled, and the post-upload scan gives up on a server that never answers within its timeout.
- Rust core: kept resume files (`.part`, `.part.json`) are no longer listed as local games or offered for upload, and an upload whose scan failed no longer caches the game as rom 0, which sent saves to the wrong place; old rom 0 entries are dropped. The upload message now says to scan in RomM, then run `romhop scan`.
- Rust core: downloading a multi-disc game no longer loads the whole bundle into memory, so large games fit on a Steam Deck. A broken bundle leaves no half-written game and does not damage an existing one.
- Rust GUI: the Upload dialog and the scan result upload no longer hang on loading (platform names were locked twice on one thread), which could also freeze the gallery (TASK-086).
- Rust: an empty stored token counts as not logged in for the CLI as well as the GUI, and URL credentials no longer show in the GUI connection tooltip or activity log (TASK-076.04).
- Rust GUI: when the token cannot be stored, the wizard and Settings no longer save the URL without it (TASK-076.05).
- Rust GUI: error messages no longer tell you to run CLI commands (TASK-076.06, TASK-076.07).

### Changed

- Dev builds optimise dependencies (`[profile.dev.package."*"] opt-level = 2`): cover decode+resize 12x faster in debug builds; first build after the change is slow (TASK-072.33).
- Rust CLI: the frog help now also decorates subcommand `--help`, re-wraps the body to the terminal width and draws coloured panels like the Python CLI (TASK-072.31); piped output stays plain.
- **Rust: save sync no longer pushes anything at startup (TASK-072.22).** Like the Python app, `romhop sync` and the GUI watcher upload only files that change while watching; the startup reconcile pass and the persisted `sync_seen.json` digests are gone.

- **Gallery covers now render at full tile width with a cleaner downloaded banner (TASK-064).** Cover art scales to the full inner tile width instead of being height-bound, so portrait box-art no longer shows letterbox bars on the left/right and every cover in a row shares the same width. Each cover label is sized to its art (top-anchored), so a shorter wide-aspect cover (e.g. a GBA compilation) frees vertical room for the name below instead of being padded out. The green *DOWNLOADED* banner overlays the top edge of the cover art with its top aligned across the grid, and the old grey dim box is gone.

- **Download and update flows no longer share the progress bar without isolation (TASK-029).** `MainWindow` now tracks `_progress_owner` (`"download"` | `"update"` | `None`). `_claim_progress(owner)` / `_release_progress(owner)` are the only entry points for show/hide; stale callbacks from the losing flow early-return without touching the bar. Clicking "Update" while a download is running cancels the download first, then claims the bar. `_on_update_failed` releases the bar and re-enables the download button (previously the bar was left stuck at "Updating…"). `_start_download` is a no-op when the update flow owns the bar.

- **Qt plugin exclusions moved from `build_appimage.sh` post-hoc deletion to PyInstaller spec (TASK-028).** `libqtiff.so`, `libqjasper.so`, and `libqatspiplugin.so` are now filtered out in `romhop.spec` alongside `libxkbcommon`, so they are never bundled regardless of SONAME changes on the build host. The fragile `find … | xargs rm` block in `build_appimage.sh` is removed.

- **DetailPanel image header no longer flips or flashes between cover and screenshot.** Both loaders raced for the same slot, so the displayed image was nondeterministic and re-clicking flashed cover→screenshot every time. Games with a screenshot now load only the screenshot (no cover-upgrade flash), and loaded images are cached per game so re-selecting one re-displays it instantly instead of blanking to a placeholder and reloading.

- **DetailPanel sidebar now stays a fixed 300 px wide.** Previously the panel resized with each game selection as word-wrapped labels responded to varying content; long descriptions, summaries, and file lists now scroll inside the panel rather than pushing it wider or taller.

- **Search bar clears when switching between library and settings views.** Previously the search text carried over, leaving stale filter state in the newly activated view.

- **Pull no longer aborts on orphan save/state rows.** When RomM lists a save or
  state whose content blob is missing (HTTP 404 on `/content`), the file is
  skipped rather than crashing the entire pull. These orphans are reported as a
  separate *Missing on RomM* count — kept distinct from genuine local write
  *failures* so a server-side orphan no longer looks like the pull broke. Auth
  errors (401/403) and server errors (5xx) still surface as hard failures.

### Added

- **In-app Activity log panel (TASK-013.03).** New `gui/activity_log.py` adds `ActivityLogView`: a `QListWidget`-backed panel showing sync/download/error events newest-first, with timestamps and error rows highlighted in red. Accessible via an "Activity" button in the bottom bar; toggling it opens/closes the panel as a third page in the central `QStackedWidget`. On open it populates from `ActivityHub`'s 200-event ring buffer and live-appends new events while visible. Session-only — nothing written to disk.

- **Opt-in OS desktop notifications for activity events (TASK-013.02).** New `desktop_notifications` bool setting (Behavior group, default off) fires `tray.showMessage` for sync pushes, completed downloads, and errors. Focus-gated: suppressed when romhop is the active window so the toast already covers it. The toggle is shown disabled with a hint when no system tray is available.

- **Toast notifications for sync/download/error activity (TASK-013.01).** New `gui/toast.py` adds a `ToastWidget` (frameless child overlay, word-wrapped message, ×-dismiss button) and `ToastManager` (capped stack of 3 above the bottom bar, bottom-right). Info toasts auto-dismiss after 4 s; error toasts are sticky until clicked. `MainWindow` subscribes `ActivityHub.event` to `ToastManager.post` and repositions the stack on resize. Fires for all three activity kinds.

- **Activity event model + hub foundation (TASK-013.04).** New Qt-free `activity.py` module defines `ActivityKind` (`SYNC_PUSH`, `DOWNLOAD_DONE`, `ERROR`) and a frozen `ActivityEvent` dataclass with pre-rendered message and tz-aware timestamp. `sync.py` now emits `SYNC_PUSH` events via `on_event`; `download.py` emits `DOWNLOAD_DONE` on successful write. `ActivityHub` QObject (owned by `MainWindow`) aggregates events from all worker threads via queued signals into a capped 200-event ring buffer — the shared source all three activity renderers (toast/.01, desktop notif/.02, log/.03) will read from.

- **Detail panel redesign.** The Detail panel now shows a rich layout: cover art
  (200 px image header, with screenshot replacing it once loaded off-thread), a
  clean title with parenthetical tags stripped, colored tag chips for regions
  (with flag emojis), languages, revision, and tags in a wrapping FlowLayout,
  the human-readable platform name, and a scrollable metadata/summary block —
  with action buttons pinned at the bottom. File list removed.

- **App-level theming: theme applied at startup, on save, and on OS scheme change (TASK-055).** `app.run()` calls `theme.apply_theme(app, settings)` immediately after `QApplication` is created, so every top-level window is styled before any widget appears. `colorSchemeChanged` is connected to re-apply the theme live when the OS color scheme changes (relevant in `system` mode). `apply_settings` also re-applies the theme on settings save so a mode change takes effect without a restart. `MainWindow` no longer sets its own stylesheet — per-window `self.setStyleSheet` and the now-unused `theme` import are removed.

- **Game Detail panel.** Clicking a game tile (body, not the checkbox) opens a
  Detail panel docked to the right of the library grid. It shows name,
  platform, and file list instantly, then fills in RomM-fetched metadata
  (summary, release date, genres, file size) off the UI thread. Results are
  cached per game so switching between titles is instant. A close button
  dismisses the panel without affecting the library.
- **Tile checkbox/body split.** The checkbox now selects only when clicked
  directly; clicking anywhere else on the tile opens the Detail panel. Batch
  selection behavior is unchanged.
- **Per-game actions — context menu and Detail panel buttons.** Right-clicking
  a tile and the Detail panel both expose the same set of actions:
  - *Download* (or *Re-download* when already on disk) — single-game download
    reusing the existing download worker.
  - *Open in RomM* — opens the game's page in the system browser.
  - *Open containing folder* — opens the game's on-disk directory in the file
    manager; disabled when the game is not downloaded.
- **Per-game Pull savegames.** A *Pull savegames* action in both the context
  menu and Detail panel downloads saves and savestates for one game from RomM
  — no need to run a full pull. Works whether or not the game is downloaded
  locally; files land in the configured saves/states directories. When a local
  file differs from the RomM copy, a per-file conflict dialog shows both
  timestamps (remote vs. local) so you can choose to keep the local version or
  take the remote one.
- Rust GUI: new color themes moss (default), charcoal and espresso, each dark and light, replacing the blue-gray look. The family is picked in Settings from preview cards (or `romhop config set theme espresso`) and applies on Save; each follows the light/dark/system setting.

- **Rust GUI redesign (TASK-077, TASK-073)**: every screen has the new look and works by keyboard.
- Rust GUI: Download on the detail panel while another download runs now adds the game to the queue instead of doing nothing.
- Rust GUI: the download footer and tray tooltip show how many games are left instead of a batch position like 2/5.
- Rust GUI: the tray icon is a disc (grey off, green watching, orange busy, red error) instead of a square (TASK-078).
- Rust GUI: the tray icon no longer stays orange once sync is watching.
- Rust GUI: hovering the tray icon shows the download and sync status; the tray no longer needs GTK.
  - New theme tokens (control, strong border, hover, focus and scrim colors, a small radius, two more type sizes) in all three families; every text and edge pair is contrast-tested.
  - JetBrains Mono (SIL OFL 1.1) ships with the GUI and is used everywhere, with ligatures off; the license text is added to the AppImage and Windows packages.
  - Buttons and checkboxes are reachable with Tab and work with Enter and Space; keyboard focus shows a ring. A checkbox label is part of the click target, search fields have a clear button, and busy indicators stand still when the desktop asks for reduced motion.
  - New shared widgets: a keyboard-driven dropdown (single and multiple choice, counts, type-ahead), a segmented choice and a draggable scrollbar.
  - The window has the stripe frame with frog and wordmark, colored tabs that run into the content panel, and a minimum size of 820×600. The detail panel is narrower (284 px), and the gallery no longer clips its last column.
  - Dialogs keep the keyboard focus inside and give it back on close. Esc runs the dialog's cancel action (a save conflict keeps the local file; nothing happens while saving or removing), clicks on the backdrop do nothing, and long content scrolls while title and buttons stay visible.
  - The window draws its own controls: close, maximize and minimize sit on the stripe ends, the header moves the window and the edges resize it. With server-side decorations only the stripes show.
  - Gallery: platforms are a dropdown with counts instead of chips, the filters fold into a Filters menu in narrow windows, and every empty, loading and error state says what to do next. An empty library no longer says "No games match the filter.". Tiles grow to fill the row, and the grid works by keyboard.
  - Detail panel: close button (and Esc), fields in columns, a scrolling body with the actions always visible, and Try again when loading fails.
  - Footer and header: every download state has a fixed place, a failed game is no longer hidden by the next one, and each failed game is listed in Activity. The update banner sits in the header without moving anything, and a failed update can be retried. Toasts no longer cover controls, and an info toast never drops an unread error.
  - Settings: clearer groups, labels and help, the color theme picker (wraps in a narrow column), actions in a "Tools" panel, a save bar that says what is wrong and marks the field, and an empty state for a search without a hit.
  - The Activity log scrolls and has an empty state.
  - Setup wizard: fixed size, step bars, errors next to what failed, and Next stays off without a ROMs folder.
  - Upload: a running upload can always be stopped. "Close, keep uploading" and "Stop upload" are separate buttons, `Upload…` reopens the running upload, and a second batch cannot start meanwhile.
  - The save conflict dialog says that the RomM save replaces the local file for good, and Esc keeps the local save. Remove has a red button and starts with focus on Cancel.


- **Rust app: diagnostic log (TASK-084.03).** CLI and GUI write a rotating log (1 MB x 5) with API token, RomM host and home path redacted. `-v`/`--verbose` or the Debug log setting adds detail; `-v` also prints it. Settings, Tools: Open log folder and Export logs.

- Rust app updater (Linux, installed copies only): checks GitHub Releases, downloads the installer and verifies it against `SHA256SUMS` before and again right before running it. "Restart now" or a queued update installs and reopens the app; after "Later" it installs on the next full quit (TASK-084.04).
- Rust app startup: `romhop` without arguments opens the GUI (`--tray` starts it hidden), `--smoke-exit` checks that the GUI can start, and on Linux `--uninstall` removes the app, command link, menu entries and icons, asks before deleting settings and cache, and never touches ROMs or saves. Library paths left over from the Python app are dropped at startup (TASK-084.05).
- Rust app: the Linux AppImage installs into `~/.local/lib/romhop`, also over the Python v0.1.4. It first checks that the app can start on this system and otherwise leaves the old install as it is. It refreshes the `romhop` command, menu entries and icons on every run; only a first install starts the app. `packaging/linux/build_appimage.sh` now builds this from a stripped release binary (TASK-084.06).
- Rust app: the Linux install adds the app icon in 16, 32, 48, 64 and 128px as well as 256px and SVG, so small places like the taskbar get the matching drawing; uninstall removes them (TASK-079).
- Releases now ship the Rust app, built on Ubuntu 22.04. Linux only until the Windows installer exists (TASK-084.08).

- **What's new.** After an update romhop shows what changed, once. Settings → Tools → What's new opens it again any time.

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
