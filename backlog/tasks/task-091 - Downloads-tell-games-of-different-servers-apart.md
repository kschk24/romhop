---
id: TASK-091
title: 'Downloads: tell games of different servers apart'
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
ordinal: 210000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Queue entries and the 'game is on disk' event use the RomM id alone. After the RomM address changed, a new game with the same id as a queued old one is silently not added, and a finished old game marks the wrong game as downloaded until the next reload. Found in the final review of TASK-088.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A game with the id of a queued game from another server can be added
- [ ] #2 A finished game marks only the game of its own server as downloaded
<!-- AC:END -->
