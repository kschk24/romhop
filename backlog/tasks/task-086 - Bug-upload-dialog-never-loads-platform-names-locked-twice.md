---
id: TASK-086
title: 'Bug: upload dialog never loads (platform names locked twice)'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:29'
updated_date: '2026-12-22 09:37'
labels:
  - rust-rewrite
  - rust-gui
  - bug
dependencies:
  - TASK-085.06
references:
  - crates/romhop-ui-model/src/real/upload.rs
priority: high
ordinal: 187000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
RealUpload::candidates() holds the platform names mutex and then calls discover(), which locks the same mutex on the same thread. The call never returns once RomM is configured and the ROMs folder is usable. The Upload dialog stays on loading, and the scan result dialog makes the same call. The lock stays held, so library loading and platform names in the gallery can block too and freeze the window.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 candidates() returns the unmatched local games against a RomM test server
- [x] #2 A regression test in romhop-ui-model/tests/real.rs fails without the fix; it uses a timeout so it cannot hang the suite
- [x] #3 No service method holds the names lock across a network call or a call that locks names again
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Failing timeout test in romhop-ui-model/tests/real.rs
2. Lock names after discover() in candidates()
3. Check other names() lock sites
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Reproduced 2026-12-22 in a temp copy: one local game (roms/gb/Tetris.gb), server answers /api/roms with {"items":[],"total":0} and /api/platforms with []. candidates() run in a thread, recv_timeout 20 s: timed out after the first /api/roms request. Fix that passed, together with the 12 existing tests in tests/real.rs: call self.discover(..)? first and take self.0.names() afterwards.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
candidates() now locks platform names only after discover() (mutex not reentrant). Added upload_candidates_lists_unmatched_games (20 s timeout; timed out before fix) and /api/platforms route in fake server. Other names() sites drop the guard at statement end; scan uses fresh_names(). cargo test -p romhop-ui-model, clippy -D warnings, fmt --check pass. GUI Upload dialog not manually tested.
<!-- SECTION:FINAL_SUMMARY:END -->
