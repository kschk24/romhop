---
id: TASK-076
title: 'Hexagonal core: Service Layer owns every shared use case'
status: Done
assignee: []
created_date: '2026-12-21 12:52'
updated_date: '2026-12-22 11:04'
labels:
  - rust-rewrite
  - core-dedup
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
priority: high
ordinal: 120000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rust rewrite follows Hexagonal Architecture (Ports and Adapters). romhop-core's Service Layer must offer every application operation (use case) as ONE function. Driving adapters (romhop-cli cmd_*.rs, romhop-ui-model src/real/*.rs) only pick inputs and map core events/results to text or AppEvents: no loops, skip decisions, cache seeding, path computing or error wording. Driven adapters (RomM HTTP client, keyring TokenStore, filesystem) sit behind ports (traits). vm/* holds presentation state only. Logic one adapter needs and another duplicates = bug (DRY).

Trigger 2026-12-21: GUI real services re-implemented the CLI download loop around download_rom and lost the already-local skip; upload platform-create + session path also duplicated.

Plan: A audit -> B download/upload fix (in flight) -> fix subtasks per audit finding group -> Z guard.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Audit done and every finding has a fix subtask or a documented won't-fix
- [x] #2 No use-case orchestration remains in cmd_*.rs or real/*.rs
- [x] #3 Architecture rule documented and guarded (subtask Z)
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
All 11 subtasks Done. Verified 2026-12-22: check_core_rule.sh passes (CI step in rust.yml), cargo test --workspace 565 passed / 0 failed, adapter files scanned for loops/filtering/filesystem use: no use-case logic duplicated between CLI and GUI. Left as frontend behaviour, not moved: real/download.rs run_roms (fails every item on setup error; decides when a batch reads as cancelled); cli name/platform term matching in cmd_download/cmd_upload/cmd_pull (input selection). The guard only covers download_rom, run_upload_batch, upload_game, download_cover.
<!-- SECTION:FINAL_SUMMARY:END -->
