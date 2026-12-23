---
id: TASK-093
title: 'Downloads: stop the queue when the mapping cache is unreadable'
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
priority: low
ordinal: 212000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
An unreadable mapping cache fails every queued game in turn. By spec 3.4 a problem that hits every game stops the queue instead and keeps the games. Found in the final review of TASK-088.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An unreadable mapping cache stops the queue with a reason and Try again
- [ ] #2 No queued game moves to Finished because of it
<!-- AC:END -->
