---
id: TASK-084.05
title: 'A: Startup contract of the installed app'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 13:33'
labels:
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 170000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
v0.1.4 restarts by running bare romhop, which does not open the Rust GUI today. Implement the flags from spec section 5. Reference: src/romhop/frozen_dispatch.py and gui/app.py.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 romhop without arguments opens the GUI; --tray starts it hidden; romhop gui still works; everything else is the CLI
- [x] #2 --smoke-exit starts the GUI stack and exits 0, or non-zero with a reason
- [x] #3 --uninstall on Linux removes app, link, desktop entries and icons, asks before deleting settings and cache, never touches ROMs or saves, and confirms completion
- [x] #4 LD_LIBRARY_PATH entries that point into the install folder are dropped on Linux
- [x] #5 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Flags routed in crates/romhop/src/startup.rs; uninstall and library-path logic in romhop_core::install; dialog and smoke in romhop-gui startup. --appimage-bootstrap exits 1 until TASK-084.06. 591 tests, clippy, core rule ok; --smoke-exit exit 0 on Wayland. Open: #3 needs a manual look at the uninstall dialog. Token stays in the keyring on uninstall, as in Python.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Installed romhop now follows the startup contract: bare/--tray open the GUI, --smoke-exit checks the GUI stack, --uninstall (Linux) removes the app and asks before deleting settings and cache, LD_LIBRARY_PATH entries inside the install folder are dropped. --appimage-bootstrap is left to TASK-084.06. Verified: 591 tests, clippy, core rule; user confirmed the uninstall dialog renders.
<!-- SECTION:FINAL_SUMMARY:END -->
