---
id: TASK-085.05
title: 'Core: bound every network wait'
status: To Do
assignee: []
created_date: '2026-12-22 08:22'
updated_date: '2026-12-22 08:23'
labels:
  - core-review-fixes
dependencies:
  - TASK-085.04
references:
  - docs/superpowers/plans/2026-12-22-core-review-fixes.md
parent_task_id: TASK-085
priority: high
ordinal: 105
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Stalled body transfers hang forever and cannot be cancelled. A /complete call over 60 s cancels an upload the server is still finishing. The scan WebSocket connect and upgrade have no deadline. ureq 3.6.0 offers timeout_per_read and timeout_per_write; a per-read timeout also applies to /complete, so handle both together.

Plan: docs/superpowers/plans/2026-12-22-core-review-fixes.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A transfer with no data for 60 s fails with Error::Network, and a stalled download keeps its resume files
- [ ] #2 A long download that keeps receiving data is not aborted
- [ ] #3 /complete may take up to 30 minutes; when its result is unknown the upload is not cancelled and RomM is checked instead
- [ ] #4 trigger_scan returns within its timeout when the server accepts the connection but never answers the upgrade
<!-- AC:END -->
