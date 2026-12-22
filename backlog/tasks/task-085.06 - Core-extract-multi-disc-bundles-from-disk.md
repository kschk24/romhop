---
id: TASK-085.06
title: 'Core: extract multi-disc bundles from disk'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:22'
updated_date: '2026-12-22 09:19'
labels:
  - core-review-fixes
dependencies:
  - TASK-085.01
  - TASK-085.05
references:
  - docs/superpowers/plans/2026-12-22-core-review-fixes.md
parent_task_id: TASK-085
priority: high
ordinal: 106
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
download.rs reads the whole multi-disc zip and every extracted file into memory, so large games can exhaust RAM on a Steam Deck. Stream entries from the .part file into a temporary game folder, then rename it into place.

Plan: docs/superpowers/plans/2026-12-22-core-review-fixes.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Memory use does not grow with bundle size
- [x] #2 A failed extraction leaves no partial game and does not damage an existing one
- [x] #3 The resulting folder, .m3u and noload.txt are the same as before
- [x] #4 Unsafe entry names are still rejected or reduced to their base name
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Failing tests (writer, scanner). 2. library::GameWriter replaces write_game. 3. download.rs extracts entry by entry from the .part file. 4. local_index ignores the staging folder.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
GameWriter stages in <system>/<game>.staging.part; new game is renamed as a folder, existing folder gets files renamed in (extra files kept). Used a writer type, not a list of readers: zip entries borrow the archive one at a time. 553 workspace tests, clippy, fmt pass. AC1 shown by chunked-copy test and code, RSS not measured.
<!-- SECTION:FINAL_SUMMARY:END -->
