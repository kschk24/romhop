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
- Actions, not local: Download, Open in RomM. Local: Pull savegames, Open in RomM, Open containing folder, Remove from this device.

## Footer
- Download: nothing selected, N selected, running (size known / unknown), cancelling, queued, update queued, item failed, finished, finished with failures, cancelled, Remove (N).
- Connection lamp: not checked, checking, connected, error with text.
- Sync: off, starting, watching, pushing, error; last message (synced file, failed file, ambiguous file).

## Downloads
- Top: two `raised` cards side by side, 124 px high, 8 px apart: the download (wider) and the speed graph. Only the download card is a drop target; a row dragged to the height of the cards, over the graph too, aims at it. The dragged copy moves up and down only, in line with the rows.
- Top card: downloading (size known / unknown), connecting, finishing, pausing, cancelling, starting (chosen with "Move to top" while the other game stops), drop target ("Drop to download now", paused "Drop to download first"), paused, paused with the update at the front, stopped by a problem (RomM not reachable, token rejected, ROMs folder unusable, disk full, other server), installing the update.
- Top card, problem text: at most 4 lines, then an ellipsis; the full text is in a tooltip. It never reaches the buttons.
- Header, not drawn: "more than 4.9 GB" without a time (a size is unknown), "less than a minute", "about 1 h 20 min".
- Without a card: nothing to download but some finished, nothing at all.
- Up next rows: default, hover, keyboard focus, "Move to top" on every game row, the first one included, not on the update row (tooltip), a partly downloaded game ("24.2/46.0 MB"), the interrupted game without buttons during the switch, "Starts next" while the current game is unpacked, two games changing places with the card, drop line while dragging, tooltips. Update row: games follow, last, version unknown, focus.
- Finished rows: failed, downloaded, already local, keyboard focus.
- Footer: running (size known / unknown, games selected, cancelling), paused, stopped, both with games selected, finished with failures, "Show downloads" / "Hide downloads", list icon without room. "Cancel all" and "Details" go away. The download part (name, bar, numbers, state text and the free space between its buttons) opens and closes the screen by click: hover background, pointer cursor, no tab stop.
- Opening and closing: the panel slides up out of the footer over the screen before it (350 ms) and back down (250 ms), clipped to the main area, with a top edge while it moves. Reversible in the middle. At once with reduced motion.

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
| Footer | shell-states, downloads-states | Update queued shows in the banner. downloads-states replaces "Cancel all" and "Details" and adds the Downloads button |
| Downloads | downloads, downloads-light, downloads-min, downloads-states | "Up next" is left out when empty, "Finished" too |
| Settings | settings, settings-more, settings-end, settings-min, settings-states | Below 1080 px the Tools panel becomes the last section of the form |
| Activity | activity, activity-empty | Scrolls as a list, same scrollbar as the gallery |
| Setup wizard | wizard, wizard-light, wizard-min, wizard-states | Save failed: same place and style as the folder problem |
| Upload | upload, upload-min, upload-states | Stopping: button disabled, "Stopping…". Stopped: "Upload stopped" in `text_dim`. Failed games: error line in the place of "2 games uploaded" |
| Scan result | scan | Stopped and failed as in Upload |
| Save conflict, Remove | conflict-remove | More than six local-only games: the list scrolls |
| Shared widgets | widgets, widgets-light | |
