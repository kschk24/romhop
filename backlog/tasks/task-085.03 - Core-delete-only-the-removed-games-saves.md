---
id: TASK-085.03
title: 'Core: delete only the removed game''s saves'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:22'
updated_date: '2026-12-22 08:42'
labels:
  - core-review-fixes
dependencies:
  - TASK-085.02
references:
  - docs/superpowers/plans/2026-12-22-core-review-fixes.md
parent_task_id: TASK-085
priority: high
ordinal: 103
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Removing a game with delete saves on also deletes saves of a game with the same name on another system, because remove_local.rs matches by name in every core folder.

Plan: docs/superpowers/plans/2026-12-22-core-review-fixes.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Removing GB Tetris with delete saves on keeps the NES Tetris saves and states in their core folder
- [x] #2 In flat or unknown core folders, a save whose name another cached game shares is kept
- [x] #3 core_overrides are respected and the report says how many files were kept
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
remove_local.rs decides save ownership by core folder system, falling back to name sharing in flat/unknown folders. RemoveReport.saves_kept and RemoveSummary.saves_kept added; result line reports the count. Workspace tests (539), clippy, fmt pass on Linux.
<!-- SECTION:FINAL_SUMMARY:END -->
