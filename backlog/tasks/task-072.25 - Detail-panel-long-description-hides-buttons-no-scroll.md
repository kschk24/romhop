---
id: TASK-072.25
title: 'Detail panel: long description hides buttons, no scroll'
status: Done
assignee: []
created_date: '2026-12-21 13:40'
updated_date: '2026-12-22 01:25'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-smoke-fixes
  - rust-gui-p3
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
ordinal: 132000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Smoke 2026-12-21: for Metal Gear (msx2) the summary is so long that the detail panel's action buttons (Download / Open folder / Open in RomM / Close) are pushed off-screen and the panel cannot scroll (screens/detail.rs).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Description collapsed to max 10 lines by default with a Show more / Show less toggle; toggle only shown when the text exceeds 10 lines
- [x] #2 Action buttons always visible: pinned footer (flex_none) under a scrolling body (flex_1 min_h_0 overflow_y_scroll), same pattern as the Settings footer
- [x] #3 Panel body scrolls when metadata + expanded description exceed the window height
- [x] #4 Collapse state resets when another game is focused; logic in romhop-ui-model vm/detail.rs with unit tests; cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->
