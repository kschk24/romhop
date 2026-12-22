---
id: TASK-094
title: 'GUI: sync on its own thread, buttons named by entry'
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
ordinal: 213000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Two older weaknesses found while building TASK-088. The sync watcher holds one of the few GPUI background workers for good, which can stall other background work on small machines; downloads already have their own thread. Buttons in gallery, activity and upload lists may be identified by row position, so a click can land on another entry when the list changes between press and release. The lists were not checked yet.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The sync watcher runs on its own thread and stops at quit
- [ ] #2 Gallery, activity and upload lists were checked, and buttons that act on an entry are identified by it
<!-- AC:END -->
