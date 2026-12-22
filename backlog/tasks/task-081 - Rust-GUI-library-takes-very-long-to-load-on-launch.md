---
id: TASK-081
title: 'Rust GUI: library takes very long to load on launch'
status: Done
assignee: []
created_date: '2026-12-22 05:44'
updated_date: '2026-12-22 05:51'
labels:
  - rust-gui
  - gui-feedback
dependencies: []
priority: high
ordinal: 162000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Library load on launch is slow with well over 800 roms. list_roms pages sequentially by 100 with no cache. Measure first, then fix.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Load time measured before and after
- [x] #2 Library appears noticeably faster on launch
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Page size 1000 (advance by rows received); library.json cache shown before refresh. 1261 roms: 12.3s -> 6.5s fresh, 29ms cached.
<!-- SECTION:FINAL_SUMMARY:END -->
