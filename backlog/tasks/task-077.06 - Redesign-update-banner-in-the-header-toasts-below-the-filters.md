---
id: TASK-077.06
title: 'Redesign: update banner in the header, toasts below the filters'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 04:30'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.04
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 147000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Banner and toasts have no fixed place today. The banner moves into the empty part of the header without shifting the layout; toasts stop covering controls and never drop an unread error.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §5.4, 5.5
Mockups: docs/design/screens/shell-states.svg, docs/design/screens/shell-busy.svg, docs/design/screens/shell-min-busy.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 All seven visible banner states render as in shell-states.svg and none moves other content
- [x] #2 A failed update offers Try again, which repeats the failed check or download
- [x] #3 Toasts appear at the position given in the spec on all three routes and stay under an open dialog
- [x] #4 At most three toasts: an info toast never removes an unread error (unit test with three errors plus one info)
- [x] #5 Info toasts disappear after 4 s, errors stay until dismissed; the X button works by keyboard
- [x] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Banner and toasts per spec §5.4/5.5. Banner states covered by view-model tests; only the blocked state checked by screenshot.
<!-- SECTION:FINAL_SUMMARY:END -->
