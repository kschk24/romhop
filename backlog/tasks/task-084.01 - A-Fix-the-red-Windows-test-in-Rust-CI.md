---
id: TASK-084.01
title: 'A: Fix the red Windows test in Rust CI'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 13:12'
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
- [x] #2 The windows and linux jobs of rust.yml pass
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Cause: test was wrong, not the code. The assert formatted roms_root.join("gb/Local.gb"), which keeps the forward slash on Windows; game_file_path joins segment by segment. Fixed in the test; passes on Linux. Windows not yet verified: needs a push so rust.yml runs. cargo test stops at the first failing test binary, so later tests may still fail there.

2026-12-22: ran all core and CLI test binaries in the Win11 VM (cross-built x86_64-pc-windows-gnu): no failures or timeouts, one test ignored in token. Windows-target clippy and Linux test/clippy/fmt are clean. AC 2 still open: rust.yml (MSVC) has not run, needs a push.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The test was wrong on Windows, not the code: it compared a printed path built with a forward slash. Fixed in download_batch.rs; also run in the Win11 VM. rust.yml run 51061630729 passed on linux and windows.
<!-- SECTION:FINAL_SUMMARY:END -->
