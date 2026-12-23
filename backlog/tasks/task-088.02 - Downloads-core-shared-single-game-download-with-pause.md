---
id: TASK-088.02
title: 'Downloads core: shared single-game download with pause'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-22 21:35'
labels:
  - rust-gui
  - downloads-view
dependencies: []
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
  - docs/superpowers/plans/2026-12-22-downloads-view.md
parent_task_id: TASK-088
priority: high
ordinal: 200000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
CLI and download manager need one shared function for a single game, and pausing must keep the partial file, which cancel deletes today. Plan task 2, spec 5.2.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md
Plan: docs/superpowers/plans/2026-12-22-downloads-view.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Pausing a single-file game keeps the partial file and the next attempt continues with a Range request; a bundle starts over
- [x] #2 HTTP 5xx and a full disk keep a resumable partial file; cancel still deletes it
- [x] #3 The partial file of a removed game can be deleted through one core function
- [x] #4 download_batch uses the shared function and the CLI download tests pass unchanged
- [x] #5 check_core_rule.sh guards the new function
- [x] #6 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
One shared core function downloads a single game for the CLI and the coming download manager. Pausing keeps the partial file; so do server errors, a rejected token and a full disk. Cancel still deletes it. Commits 915d84a, 6dc7913; 615 tests pass; reviewed.
<!-- SECTION:FINAL_SUMMARY:END -->
