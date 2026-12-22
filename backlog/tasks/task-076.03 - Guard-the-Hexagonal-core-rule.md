---
id: TASK-076.03
title: Guard the Hexagonal core rule
status: To Do
assignee: []
created_date: '2026-12-21 12:52'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-076.01
  - TASK-076.02
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
ordinal: 123000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Keep the Service Layer rule from eroding after the dedup.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Project CLAUDE.md + CONTEXT.md document Hexagonal Architecture, Service Layer, driving/driven adapters and the adapter rule
- [ ] #2 Review checklist line: loop/decision logic in cmd_*.rs or real/*.rs = bug
- [ ] #3 Decide on CI grep that fails when core building blocks (download_rom(, run_upload_batch() are called outside romhop-core; implement or document won't-do
<!-- AC:END -->
