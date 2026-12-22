---
id: TASK-077.03
title: 'Redesign: dropdown, segmented choice and scrollbar widgets'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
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
- [ ] #1 Dropdown opens with click, Enter, Space or Down; arrows, Home, End and first-letter jump move; Enter picks; Esc and an outside click close it and focus returns to the trigger
- [ ] #2 Dropdown supports single and multiple choice, counts, and at most 10 visible rows before it scrolls
- [ ] #3 A non-default value shows a check mark and bold label
- [ ] #4 The menu is never cut off by the window edge or a scroll container
- [ ] #5 Segmented choice is one tab stop, Left and Right change the value
- [ ] #6 The scrollbar shows only when content overflows, follows wheel scrolling and can be dragged; it works with a plain scroll area, uniform_list and list
- [ ] #7 Selection and highlight logic is in romhop-ui-model with unit tests
- [ ] #8 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
