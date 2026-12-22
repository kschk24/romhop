---
id: TASK-077.13
title: 'Redesign: scrolling Activity log with empty state'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 05:03'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.03
  - TASK-077.04
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 154000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Long logs are clipped today and cannot be scrolled.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §10
Mockups: docs/design/screens/activity.svg, docs/design/screens/activity-empty.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 500 entries with different heights scroll by wheel, scrollbar and keyboard
- [x] #2 New entries do not move the view when the user has scrolled away from the top
- [x] #3 Errors have a glyph as well as a color; long messages wrap at 640 px
- [x] #4 An empty log shows the copy from §10
- [x] #5 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Activity log uses GPUI list + ListState: scrolls by wheel, scrollbar and keys, keeps a scrolled view in place, empty state.
<!-- SECTION:FINAL_SUMMARY:END -->
