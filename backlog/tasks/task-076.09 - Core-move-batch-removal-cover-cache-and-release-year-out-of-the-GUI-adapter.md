---
id: TASK-076.09
title: 'Core: move batch removal, cover cache and release year out of the GUI adapter'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:29'
updated_date: '2026-12-22 10:52'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-076.08
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
priority: medium
ordinal: 193000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
real/library.rs holds use-case logic: the removal loop with its counts and error collection, the cover disk cache (read, refetch empty files, write) and parsing the release year. Proposed: core remove_games, cover_bytes and year_of; the adapter only maps results.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 real/library.rs has no removal loop, cover file access or date parsing
- [x] #2 GUI behaviour is unchanged
- [x] #3 Core tests cover partly failed removal, an empty cached cover file and the year formats tested today
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. core remove_local::remove_games + RemoveSummary (re-exported by ui-model). 2. core cover_cache::cover_bytes, connects only on miss. 3. RomMeta.release_year parsed in core. 4. Core tests.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Core has remove_games/RemoveSummary, cover_cache::cover_bytes and romm_client::year_of (RomMeta.release_year). Adapter only maps. ServiceError::from now uses the GUI wording. Tests + clippy pass.
<!-- SECTION:FINAL_SUMMARY:END -->
