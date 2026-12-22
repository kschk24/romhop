---
id: TASK-077.08
title: 'Redesign: gallery filter rows and empty states'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 04:20'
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
ordinal: 149000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The platform chips grow without limit and an empty library says "No games match the filter.". Filters become dropdowns, and every state says what to do next.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §6.1, 6.5
Mockups: docs/design/screens/gallery.svg, docs/design/screens/gallery-min.svg, docs/design/screens/gallery-states.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Search, platform, regions, languages, Downloaded only and sort work as before through the new controls; platform shows counts
- [x] #2 Below 720 and 480 px inner width the filters move into the Filters menu as specified, and its label counts the active filters
- [x] #3 The count line shows total, filtered and selected numbers
- [x] #4 Loading, scanning, not connected, load failed, empty library and no match each show their own copy and buttons from §6.5
- [x] #5 Clear filters resets search and every filter
- [x] #6 Loading and scanning do not move the grid
- [x] #7 Count, label and state logic is in vm/gallery.rs with unit tests
- [x] #8 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Filter rows with dropdowns, Filters menu at narrow widths, count line, per-state copy. Commit e99790a. Visual check in running app left to TASK-077.17.
<!-- SECTION:FINAL_SUMMARY:END -->
