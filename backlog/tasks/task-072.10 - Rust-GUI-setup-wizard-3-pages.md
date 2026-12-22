---
id: TASK-072.10
title: 'Rust GUI: setup wizard (3 pages)'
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
priority: high
ordinal: 110000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Setup wizard: 3 pages, auto-launch when connection incomplete, Test blocks Next, opt-in scan, retroarch detection (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Auto-launches when unconfigured
- [ ] #2 Test blocks Next until ok
- [ ] #3 Ported tests pass
<!-- AC:END -->
