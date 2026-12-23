---
id: TASK-090
title: Upload batch overwrites mapping cache entries
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 23:30'
updated_date: '2026-12-23 01:36'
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
- [x] #1 An entry written by a download or scan during an upload batch is still there after the batch
- [x] #2 A test covers it
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Failing test: an entry written during an upload batch survives it. 2. upload_game seeds through mapping_cache::update (re-read, add, write) instead of saving its long-held copy. 3. Fix the WRITING doc comment, CHANGELOG Unreleased.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Upload seeding now goes through mapping_cache::update (re-read, add, write) instead of saving the copy loaded before the batch. Test batch_keeps_entries_others_wrote_while_it_ran failed before the fix. cargo test --workspace, clippy, fmt and the core rule script pass.
<!-- SECTION:FINAL_SUMMARY:END -->
