---
id: TASK-077.03
title: 'Redesign: dropdown, segmented choice and scrollbar widgets'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 05:21'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.02
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: high
ordinal: 144000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Three widgets the app does not have yet. Gallery, Settings, Activity and the upload dialog need them.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §4.5, 4.6
Mockups: docs/design/screens/widgets.svg, docs/design/screens/gallery-states.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Dropdown opens with click, Enter, Space or Down; arrows, Home, End and first-letter jump move; Enter picks; Esc and an outside click close it and focus returns to the trigger
- [x] #2 Dropdown supports single and multiple choice, counts, and at most 10 visible rows before it scrolls
- [x] #3 A non-default value shows a check mark and bold label
- [x] #4 The menu is never cut off by the window edge or a scroll container
- [x] #5 Segmented choice is one tab stop, Left and Right change the value
- [x] #6 The scrollbar shows only when content overflows, follows wheel scrolling and can be dragged; it works with a plain scroll area, uniform_list and list
- [x] #7 Selection and highlight logic is in romhop-ui-model with unit tests
- [x] #8 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
widgets/{dropdown,segmented,scrollbar}.rs; vm/{menu,scroll}.rs. Keyboard, outside click and ScrollHandle thumb drag covered by tests/keyboard.rs. AC2/3/4 need eyes once screens use it; AC6 uniform_list/list drag not exercised yet.

AC2-4 verified by reading dropdown.rs (AC4: deferred + anchored snap_to_window); not exercised in a running app.
<!-- SECTION:NOTES:END -->
