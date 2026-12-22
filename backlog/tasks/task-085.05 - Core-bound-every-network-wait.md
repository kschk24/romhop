---
id: TASK-085.05
title: 'Core: bound every network wait'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:22'
updated_date: '2026-12-22 09:15'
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
- [x] #1 A transfer with no data for 60 s fails with Error::Network, and a stalled download keeps its resume files
- [x] #2 A long download that keeps receiving data is not aborted
- [x] #3 /complete may take up to 30 minutes; when its result is unknown the upload is not cancelled and RomM is checked instead
- [x] #4 trigger_scan returns within its timeout when the server accepts the connection but never answers the upgrade
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Failing tests with short timeouts (RommClient::set_timeouts test seam).
2. Agent: timeout_per_read/write 60 s; ureq >= 3.6.
3. /complete: per-request 30 min; Network/502/504 = unknown: no cancel, end session, Error::Unconfirmed.
4. upload_game: scan, then look up unconfirmed files; success or 'unconfirmed'.
5. trigger_scan: one deadline over TCP connect, TLS, upgrade and scan.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
60 s per-read/write limit (ureq >= 3.6); /complete gets 30 min, Network/502/504 = Error::Unconfirmed (no cancel, looked up after the scan); trigger_scan deadline covers connect, TLS, upgrade. Scan socket no longer follows redirects; DNS lookup bounded only by the OS. fmt, clippy, 549 workspace tests pass.
<!-- SECTION:FINAL_SUMMARY:END -->
