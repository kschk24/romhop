---
id: TASK-072.08
title: 'Rust GUI: upload dialog'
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
ordinal: 108000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Upload dialog with platform filter, checkbox picker, progress, crash-safe session notice (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Platform filter works fully (cf TASK-063)
- [ ] #2 Progress from UploadEvent
- [ ] #3 Ported tests pass
<!-- AC:END -->
