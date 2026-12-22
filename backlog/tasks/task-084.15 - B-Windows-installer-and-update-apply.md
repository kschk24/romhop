---
id: TASK-084.15
title: 'B: Windows installer and update apply'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
labels:
  - rust-cutover
dependencies:
  - TASK-084.04
  - TASK-084.12
  - TASK-084.14
  - TASK-084.08
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 180000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Adapt packaging/windows/romhop.iss to the Rust files, keep its identity, and add the Windows part of the updater.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Same AppId, install folder and silent flags; the file is named romhop-setup-<version>.exe
- [ ] #2 Installs romhop.exe and romhop.com, embeds docs/design/icon.ico, includes OFL.txt and deletes the old _internal folder
- [ ] #3 Works as a silent upgrade while v0.1.4 is running
- [ ] #4 The Rust updater exits the app before files are replaced; it reopens the app after Restart now, but not after Later
- [ ] #5 The release workflow publishes it next to the AppImage and lists both in SHA256SUMS
- [ ] #6 Uninstall still removes the PATH entry and asks before deleting settings and cache
<!-- AC:END -->
