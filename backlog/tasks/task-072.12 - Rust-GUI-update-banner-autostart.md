---
id: TASK-072.12
title: 'Rust GUI: update banner + autostart'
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
ordinal: 112000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Update flow UI (banner, restart, settings toggles) and autostart toggle via Platform trait (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Banner from UpdateEvent
- [ ] #2 Autostart via Platform
- [ ] #3 Ported tests pass
<!-- AC:END -->
