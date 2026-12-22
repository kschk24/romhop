---
id: TASK-072.23
title: 'Tray menu: jump to screens, sync toggle, download status tooltip'
status: Done
assignee: []
created_date: '2026-12-21 13:33'
updated_date: '2026-12-22 01:25'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-p3
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
ordinal: 130000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User wish 2026-12-21 (smoke 4). Tray currently only Show window / Quit.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Tray menu entries open the window directly on Library, Settings and Activity
- [x] #2 Tray menu has Start sync / Stop sync reflecting current state (same path as the bottom-bar toggle, logs activity)
- [x] #3 Tray tooltip (hover) shows running download progress (e.g. Downloading X (2/5) 43%) and sync status; idle text otherwise
- [x] #4 Menu/tooltip text built in romhop-ui-model with unit tests; cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->
