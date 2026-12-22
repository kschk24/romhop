---
id: TASK-077.10
title: 'Redesign: detail panel'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 04:48'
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
ordinal: 151000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Compact panel with a close button, fields in columns, a scrolling body and full-width actions.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §7
Mockups: docs/design/screens/gallery.svg, docs/design/screens/gallery-min.svg, docs/design/screens/detail-states.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The panel matches gallery.svg and detail-states.svg for not local, local, loading, failed, no summary and expanded summary
- [x] #2 At 820x600 the body scrolls and all actions stay visible
- [x] #3 Try again reloads the details after a failure
- [x] #4 Show more appears only above 10 lines at the new width (CHARS_PER_LINE adapted, tests updated)
- [x] #5 Esc closes the panel when focus is inside
- [x] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. vm: TextBlock enum (Loading/Failed/Summary/None) replaces summary() sentinel strings; retry(); CHARS_PER_LINE 32; tests first
2. view: header with X, scrolling body with scrollbar, fields in columns, pinned full-width actions
3. Esc closes (key context on panel), focus returns to grid
4. GUI test + screenshots, compare with mockups
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Verified: workspace tests, clippy -D warnings, fmt; screenshots detail/-min/-failed/-expanded/-light. Loading state not screenshotted (vm test only).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Detail panel rebuilt per spec §7: TextBlock enum, retry(), Esc closes and returns focus to grid.
<!-- SECTION:FINAL_SUMMARY:END -->
