---
id: TASK-085.03
title: 'Core: delete only the removed game''s saves'
status: To Do
assignee: []
created_date: '2026-12-22 08:22'
updated_date: '2026-12-22 08:23'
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
- [ ] #1 Removing GB Tetris with delete saves on keeps the NES Tetris saves and states in their core folder
- [ ] #2 In flat or unknown core folders, a save whose name another cached game shares is kept
- [ ] #3 core_overrides are respected and the report says how many files were kept
<!-- AC:END -->
