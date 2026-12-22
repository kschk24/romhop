---
id: TASK-084.01
title: 'A: Fix the red Windows test in Rust CI'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
labels:
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 166000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The windows job of rust.yml fails in already_local_game_is_mapped_and_not_downloaded (crates/romhop-core/tests/download_batch.rs, log.contains assertion). Find out whether the test or the code is wrong on Windows and fix that.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The cause is recorded in the task notes
- [ ] #2 The windows and linux jobs of rust.yml pass
<!-- AC:END -->
