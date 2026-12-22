# Screen and state inventory

Taken from `crates/romhop-gui/src` and `crates/romhop-ui-model/src/vm` on 2026-12-22 (785874a).
"Missing" = the code has no such state yet and the redesign adds it. The design is done when every line has
a mockup or a written rule.

## Shell
- Header: wordmark; three routes, active and inactive; "Upload…". Missing: focus, own window controls.
- Update banner: hidden, available, pre-release, blocked by downloads, queued, downloading (percent), ready to restart, failed. Missing: a way to retry.
- Toasts: info (4 s), error (until dismissed), at most 3, long text wraps. Missing: a rule that a new toast never drops an unread error.
- Dialog host: one dialog, later requests queue. Missing: Esc, focus moved in and back, Tab kept inside.
- Window: normal, maximized, tiled, server-side decorations. Missing: minimum size.

## Gallery
- Loading, scanning, not connected, load error, no match, normal. Missing: empty library (shows "No games match the filter.").
- Search; platform (one chip per platform, unbounded); downloaded only; region; language; five sort orders; select all; clear selection (disabled at 0); count line.
- Tile: cover loading, cover, no cover, downloaded, selected, hover, long name, long platform name. Missing: keyboard focus.

## Detail panel
- Closed; loading; failed; loaded without summary; short summary; long summary collapsed and expanded.
- Fields appear only when set: platform, regions, languages, revision, size, year, genres.
- Actions, not local: Download, Open in RomM. Local: Pull savegames, Open in RomM, Open containing folder, Remove from library.

## Footer
- Download: nothing selected, N selected, running (size known / unknown), cancelling, queued, update queued, item failed, finished, finished with failures, cancelled, Remove (N).
- Connection lamp: not checked, checking, connected, error with text.
- Sync: off, starting, watching, pushing, error; last message (synced file, failed file, ambiguous file).

## Settings
- Rows: text, path, number, bool, choice, masked token (stored / not set). Per row: clean, edited.
- Search with hits. Missing: search without hits (blank page).
- Save: clean (disabled), dirty, saving, saved, saved with warning, error. Scan: idle, running, failed.
- Actions: Cancel, Save, Scan, Upload local games, Check for updates, Run setup wizard.
- Missing: theme family picker (`Settings.theme` is neither saved nor shown).

## Activity
- Rows newest first, error rows. Missing: empty state, scrolling (long logs are clipped).

## Dialogs
- Wizard, Connection: untested, testing, connected, failed.
- Wizard, Folders: empty, detected, RetroArch not found, Next disabled without a ROMs folder.
- Wizard, Finish: scan on / off, saving, unusable folder, save failed.
- Upload: loading, load error, interrupted-session notice, platform filter, rows (free, checked, already in RomM), running, stopping, message, finished, cancelled. Missing: no local games.
- Scan result: everything matched, unmatched list, name collisions, uploading, log, cancelled.
- Save conflict: both times known, RomM time unknown.
- Remove: simple, strong (local-only games listed, extra checkbox), removing, error. Missing: destructive button style.

## Shared widgets
- Button, disabled button, checkbox, text input (empty, value, focused, selection, masked), busy indicator, tooltip, dialog frame. Missing: focus on button and checkbox, disabled and error input, dropdown.

## Coverage

| Area | Mockups | Written rules (go into the spec) |
| --- | --- | --- |
| Shell | shell, shell-light, shell-min, shell-busy, shell-min-busy, shell-dialog, shell-states | Banner hidden, maximized and tiled window, server-side decorations, toast timing and order, dialog queue |
| Gallery | gallery, gallery-wide, gallery-light, gallery-min, gallery-states | Tooltip with the full name on cut labels |
| Detail panel | gallery, gallery-min, detail-states | Closed (gallery-wide). No summary: the text block is left out. Revision is one more field row |
| Footer | shell-states | Update queued shows in the banner |
| Settings | settings, settings-more, settings-end, settings-min, settings-states | Below 1080 px the Tools panel becomes the last section of the form |
| Activity | activity, activity-empty | Scrolls as a list, same scrollbar as the gallery |
| Setup wizard | wizard, wizard-light, wizard-min, wizard-states | Save failed: same place and style as the folder problem |
| Upload | upload, upload-min, upload-states | Stopping: button disabled, "Stopping…". Stopped: "Upload stopped" in `text_dim`. Failed games: error line in the place of "2 games uploaded" |
| Scan result | scan | Stopped and failed as in Upload |
| Save conflict, Remove | conflict-remove | More than six local-only games: the list scrolls |
| Shared widgets | widgets, widgets-light | |
