---
id: TASK-088
title: Downloads screen and download manager
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-23 01:33'
labels:
  - rust-gui
  - downloads-view
dependencies: []
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
  - docs/superpowers/plans/2026-12-22-downloads-view.md
priority: medium
ordinal: 198000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The footer shows only the current game. Users cannot see what waits behind it, change the order or retry a failed game. A full-screen Downloads view, opened from the footer, shows the queue, progress, speed and finished games. A download manager in romhop-core owns all state. Work through the subtasks in dependency order on branch feat/downloads-view off main.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md
Plan: docs/superpowers/plans/2026-12-22-downloads-view.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 All subtasks are done and the whole branch is reviewed
- [x] #2 A queue saved by v0.2.0-beta.1 or beta.2 is taken over
- [x] #3 Tried by hand with a copy of a real queue file: pause, quit and start again; stop RomM during a download
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent. All subtasks done, merged into main.
<!-- SECTION:FINAL_SUMMARY:END -->
