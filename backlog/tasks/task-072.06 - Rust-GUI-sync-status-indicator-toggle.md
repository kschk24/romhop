---
id: TASK-072.06
title: 'Rust GUI: sync status indicator + toggle'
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
ordinal: 106000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Sync indicator (status-colored) and toggle wired to sync service events, tray status (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Toggle starts/stops sync service
- [ ] #2 Indicator follows SyncEvent stream
- [ ] #3 Ported tests pass
<!-- AC:END -->
