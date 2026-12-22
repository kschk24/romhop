---
id: TASK-084.05
title: 'A: Startup contract of the installed app'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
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
- [ ] #1 romhop without arguments opens the GUI; --tray starts it hidden; romhop gui still works; everything else is the CLI
- [ ] #2 --smoke-exit starts the GUI stack and exits 0, or non-zero with a reason
- [ ] #3 --uninstall on Linux removes app, link, desktop entries and icons, asks before deleting settings and cache, never touches ROMs or saves, and confirms completion
- [ ] #4 LD_LIBRARY_PATH entries that point into the install folder are dropped on Linux
- [ ] #5 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
