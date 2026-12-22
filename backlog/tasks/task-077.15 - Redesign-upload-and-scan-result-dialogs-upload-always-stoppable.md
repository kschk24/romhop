---
id: TASK-077.15
title: 'Redesign: upload and scan result dialogs, upload always stoppable'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 04:20'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.07
  - TASK-077.03
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 156000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Closing the dialog today leaves the upload running with no way to stop it. The running batch moves to the shell so it can be reopened and stopped, and both dialogs share list, progress and result states.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §12
Mockups: docs/design/screens/upload.svg, docs/design/screens/upload-min.svg, docs/design/screens/upload-states.svg, docs/design/screens/scan.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Closing during an upload keeps it running; Upload… reopens the same running upload and Stop upload stops it
- [x] #2 A second batch cannot start while one runs, from either dialog
- [x] #3 All states of §12.1 render, including nothing to upload, stopping, some failed and stopped; failed and unsent games stay checked
- [x] #4 Uploaded games change to In RomM
- [x] #5 The scan result shows the platform's display name, one hint above the list, and the everything-found state
- [x] #6 Lists are one tab stop with arrows, Space and Shift+Space; Shift-click still selects a range
- [x] #7 Batch state and counts are in romhop-ui-model with unit tests
- [x] #8 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Upload/scan dialogs: running upload reopenable and stoppable; focus moves to the top once candidates load. Commit 6f3df1f.
<!-- SECTION:FINAL_SUMMARY:END -->
