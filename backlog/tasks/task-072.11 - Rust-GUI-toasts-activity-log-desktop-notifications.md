---
id: TASK-072.11
title: 'Rust GUI: toasts + activity log + desktop notifications'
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
ordinal: 111000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Activity event renderers: toasts, session activity log panel, opt-in desktop notifications (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Toast host renders ActivityEvents
- [ ] #2 Log panel keeps session history
- [ ] #3 Opt-in notifications
- [ ] #4 Ported tests pass
<!-- AC:END -->
