---
id: TASK-077.08
title: 'Redesign: gallery filter rows and empty states'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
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
- [ ] #1 Search, platform, regions, languages, Downloaded only and sort work as before through the new controls; platform shows counts
- [ ] #2 Below 720 and 480 px inner width the filters move into the Filters menu as specified, and its label counts the active filters
- [ ] #3 The count line shows total, filtered and selected numbers
- [ ] #4 Loading, scanning, not connected, load failed, empty library and no match each show their own copy and buttons from §6.5
- [ ] #5 Clear filters resets search and every filter
- [ ] #6 Loading and scanning do not move the grid
- [ ] #7 Count, label and state logic is in vm/gallery.rs with unit tests
- [ ] #8 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
