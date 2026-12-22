---
id: TASK-076.03
title: Guard the Hexagonal core rule
status: Done
assignee: []
created_date: '2026-12-21 12:52'
updated_date: '2026-12-22 10:57'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-076.01
  - TASK-076.02
  - TASK-076.05
  - TASK-076.07
  - TASK-076.09
  - TASK-076.10
  - TASK-076.11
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
- [x] #1 Project CLAUDE.md + CONTEXT.md document Hexagonal Architecture, Service Layer, driving/driven adapters and the adapter rule
- [x] #2 Review checklist line: loop/decision logic in cmd_*.rs or real/*.rs = bug
- [x] #3 Decide on CI grep that fails when core building blocks (download_rom(, run_upload_batch() are called outside romhop-core; implement or document won't-do
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Rule + review line in CONTEXT.md and CLAUDE.md (CLAUDE.md is gitignored, local only). CI grep implemented: scripts/check_core_rule.sh, step in rust.yml linux job; covers download_rom, run_upload_batch, upload_game, download_cover (remove_local excluded: same name as a GUI service method).
<!-- SECTION:FINAL_SUMMARY:END -->
