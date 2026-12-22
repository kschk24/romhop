---
id: TASK-072.03
title: 'Rust GUI: download flow (bottom bar, speed, cancel)'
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
ordinal: 103000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Download flow UI: bottom-bar progress, speed, byte indicator, cancel whole batch, rate limit setting live (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Progress/speed rendered from DownloadEvent stream
- [ ] #2 Cancel aborts batch
- [ ] #3 Ported behaviour tests pass
<!-- AC:END -->
