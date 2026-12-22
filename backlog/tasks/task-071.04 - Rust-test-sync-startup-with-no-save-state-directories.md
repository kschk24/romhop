---
id: TASK-071.04
title: 'Rust test: sync startup with no save/state directories'
status: Done
assignee: []
created_date: '2026-12-20 21:03'
updated_date: '2026-12-21 02:02'
labels:
  - rust-rewrite
  - rust-phase2-followups
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-071
priority: low
ordinal: 96000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 skipped the sync startup test for the case where saves/states dirs are unset or missing. Add it to lock the behavior to Python.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Test covers sync start with no configured/existing directories
- [x] #2 Behavior (error vs. warning, exit code) matches Python
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
a9f5574: behavior already matched Python (banner, exit 0); tests only.
<!-- SECTION:NOTES:END -->
