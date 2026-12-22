---
id: TASK-072.07
title: 'Rust GUI: pull conflict dialog'
status: Done
assignee: []
created_date: '2026-12-21 02:24'
updated_date: '2026-12-21 03:49'
labels:
  - rust-rewrite
  - rust-gui
dependencies:
  - TASK-072.01
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
priority: medium
ordinal: 107000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Pull conflict resolution dialog (local vs remote times in local timezone, choose) (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Dialog shows both timestamps
- [ ] #2 Choice returned to pull service
- [ ] #3 Ported tests pass
<!-- AC:END -->
