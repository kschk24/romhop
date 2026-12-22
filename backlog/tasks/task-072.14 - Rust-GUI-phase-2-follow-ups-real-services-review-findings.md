---
id: TASK-072.14
title: 'Rust GUI phase 2 follow-ups: real services + review findings'
status: Done
assignee: []
created_date: '2026-12-21 03:44'
updated_date: '2026-12-22 16:12'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-p3
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
ordinal: 114000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Swarm rust-gui-p2 landed all screens against fakes. Remaining work, from the swarm reviewer (2026-12-21) and worker reports. Python GUI tests stay the checklist.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Core-backed AppServices impls; romhop gui uses them, --fake keeps fakes
- [x] #2 Tray Quit cancels running sync (shell returns before screens see Quit)
- [x] #3 Gallery reloads library on SettingsSaved (url/token/roms_root change, wizard finish)
- [x] #4 Sync restarts when saves/states dirs or sort_*_by_core change
- [x] #5 Desktop notifications fire while window closed to tray (focus read at event time)
- [x] #6 Autostart writes gui --tray (Python parity) and gui parses it to start hidden; settings save calls set_autostart on start_on_login change
- [x] #7 Update click cancels/blocks downloads; manual Check for updates button
- [x] #8 Upload progress shows (i/n) and human_size; scan headline shows collisions; scan dialog offers Upload unmatched
- [x] #9 Gallery sort control; regions/languages/tags filters wired or removed
- [x] #10 First close-to-tray shows still-running hint once per session
- [x] #11 start_pull uses GPUI background executor, not std::thread
- [x] #12 Dedup: reuse core render_field/expanduser/roms_root rule instead of copies in vm/settings.rs and vm/wizard.rs; wizard screen goes through vm.apply_detect
- [x] #13 Detail panel platform row uses LibraryService::platform_name like the gallery pill
- [x] #14 Manual desktop smoke test and IME check of text input
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
AC#1-13 verified against merged code/tests (commits 6b6036a, 44da949, 41c21e7, d471f02, 82dbb93, 86c9a9e, a9e32fa; check-for-updates button TASK-072.30). AC#14 manual smoke left open.

2026-12-22 missing: only AC#14. Manual desktop smoke test, IME check of text input, RSS vs PySide6 once. Needs a person at the GUI.

2026-12-22: desktop smoke and IME passed in the TASK-077.17 check (user report). RSS of the release build after 30 min: 965488 KB. PySide6 comparison not measured, AC14 stays open.

2026-12-22: user dropped the RSS-vs-PySide6 comparison.
<!-- SECTION:NOTES:END -->
