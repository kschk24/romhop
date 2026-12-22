---
id: TASK-084.07
title: 'A: What''s new dialog after updates and in Settings'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
labels:
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: medium
ordinal: 172000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Show CHANGELOG.md in the app so users see what changed. The version-seen rule belongs in romhop-core or romhop-ui-model, not in the widget.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Shows the full history, newest first, in one scrollable dialog that works offline and by keyboard
- [ ] #2 Opens once after an update, including the upgrade from Python v0.1.4; never on a fresh install
- [ ] #3 After a start in the tray it opens only when the window is shown
- [ ] #4 Settings Tools panel has a What's new button that opens the same dialog
- [ ] #5 Headings, lists, bold, code and links from CHANGELOG.md are readable, with no raw Markdown markers
- [ ] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
