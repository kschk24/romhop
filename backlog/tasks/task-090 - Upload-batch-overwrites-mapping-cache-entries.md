---
id: TASK-090
title: Upload batch overwrites mapping cache entries
status: To Do
assignee: []
created_date: '2026-12-22 23:30'
labels:
  - rust-gui
  - downloads-followup
dependencies:
  - TASK-088
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
priority: medium
ordinal: 209000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
An upload batch in romhop-core keeps one mapping cache for its whole run and saves it at the end. Entries that a download, scan or removal wrote meanwhile are lost, so saves of those games are no longer pushed. Found in the final review of TASK-088. Downloads already use a shared load, change, save helper in the core; use it here too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An entry written by a download or scan during an upload batch is still there after the batch
- [ ] #2 A test covers it
<!-- AC:END -->
