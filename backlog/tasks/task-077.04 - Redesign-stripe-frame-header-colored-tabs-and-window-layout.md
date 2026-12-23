---
id: TASK-077.04
title: 'Redesign: stripe frame, header, colored tabs and window layout'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-23 01:33'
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
ordinal: 145000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Replaces the plain header and bottom bar with the stripe frame from ui-template-v2.svg and puts all layout numbers in one place. Fixes gallery_columns(), which uses the full window width although the frame takes 136 px.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §5.1, 5.2
Mockups: docs/design/screens/shell.svg, docs/design/screens/shell-light.svg, docs/design/screens/shell-min.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Frog, wordmark, stripes, tabs, bars and content panel match shell.svg at 1280x800 and shell-min.svg at 820x600
- [x] #2 The wordmark is yellow in dark themes and olive in light themes
- [x] #3 The active tab runs into the content panel and is hidden behind it; tabs work by keyboard and expose their selected state
- [x] #4 Upload… sits at the right end of the tab bar
- [x] #5 The window cannot be made smaller than 820x600
- [x] #6 Layout functions in romhop-ui-model are unit tested at widths 820, 1080, 1280 and 1920; the last gallery column is never clipped, with and without the detail panel
- [x] #7 The detail panel is 284 px wide
- [x] #8 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
frame.rs paints stripes/frog/wordmark from assets/frame/*.path via vm/svg_path; layout numbers in vm/layout. Compared by headless screenshots (tests/screenshot.rs). AC5 (min size) needs a real desktop.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent.
<!-- SECTION:FINAL_SUMMARY:END -->
