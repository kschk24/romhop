---
id: TASK-084.13
title: 'B: Rust GUI on Windows'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
labels:
  - rust-cutover
dependencies:
  - TASK-084.11
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 178000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The GUI has never been built on Windows and its Platform implementation is a stub. Biggest risk for the stable release, so first get one window to draw.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 romhop gui builds and opens a window on Windows; Windows CI builds and tests all crates
- [ ] #2 Tray, single instance, autostart, open folder and URL, and notifications work
- [ ] #3 All six themes work; at 820x600 nothing is clipped
- [ ] #4 If GPUI does not work on Windows, the findings are recorded and the user decides how to continue
<!-- AC:END -->
