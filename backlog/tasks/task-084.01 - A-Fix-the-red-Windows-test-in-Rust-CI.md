---
id: TASK-084.01
title: 'A: Fix the red Windows test in Rust CI'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 12:23'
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
- [x] #1 The cause is recorded in the task notes
- [ ] #2 The windows and linux jobs of rust.yml pass
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Cause: test was wrong, not the code. The assert formatted roms_root.join("gb/Local.gb"), which keeps the forward slash on Windows; game_file_path joins segment by segment. Fixed in the test; passes on Linux. Windows not yet verified: needs a push so rust.yml runs. cargo test stops at the first failing test binary, so later tests may still fail there.
<!-- SECTION:NOTES:END -->
