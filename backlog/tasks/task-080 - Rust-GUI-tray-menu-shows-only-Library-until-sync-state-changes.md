---
id: TASK-080
title: 'Rust GUI: tray menu shows only Library until sync state changes'
status: Done
assignee: []
created_date: '2026-12-22 05:44'
updated_date: '2026-12-22 05:51'
labels:
  - rust-gui
  - gui-feedback
dependencies: []
ordinal: 161000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
First manual test of the redesign: the tray only offers Library and Quit, most visible with --fake where sync never changes. The initial menu is hard-coded instead of using the full entry list.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Tray offers the full menu right after launch
- [x] #2 A test covers the initial menu
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Shell pushes TrayVm entries when it takes the tray. Test tests/tray.rs.
<!-- SECTION:FINAL_SUMMARY:END -->
