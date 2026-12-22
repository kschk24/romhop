---
id: TASK-072.20
title: 'Gallery busy states: scan/load running indicator with animation'
status: Done
assignee: []
created_date: '2026-12-21 13:10'
updated_date: '2026-12-22 01:25'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-smoke-fixes
  - rust-gui-p3
dependencies: []
parent_task_id: TASK-072
priority: high
ordinal: 127000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Smoke 2026-12-21: after the wizard connected to RomM, the initial scan was running but the gallery still showed 'Not connected to RomM yet.' The user got no sign that anything was happening. Each long operation needs visible progress so the user feels the app is working. Investigate first why the gallery stayed in the not-configured state after wizard Finish (wizard emits SettingsSaved before starting the scan; gallery should reload on SettingsSaved when not_configured — check event order, token persist timing, reload guard in screens/gallery.rs).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 After wizard Finish the gallery never shows the not-configured empty state while a connection exists
- [x] #2 While the initial/any scan runs, the gallery (or a visible status area) shows 'Scan running…' with an animated indicator (three moving dots or a spinner)
- [x] #3 Library loading shows the same animated busy indicator ('Loading library…')
- [x] #4 Busy state ends with the result (library shown, scan summary/toast) or an error; no stale text left
- [x] #5 Busy-state selection logic (not configured / loading / scanning / error / loaded) in romhop-ui-model with unit tests; animation in romhop-gui only
- [x] #6 cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->
