---
id: TASK-084.02
title: 'A: Merge the Rust branch into main'
status: Done
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 16:44'
labels:
  - rust-cutover
dependencies:
  - TASK-077.17
  - TASK-084.01
  - TASK-085.06
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 167000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Once the redesign is finished, bring rust-gui-redesign into rust-rewrite and rust-rewrite into main. Betas are tagged from main. Python code stays in the tree as reference. Pushing needs the user's OK.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 main contains the finished redesign
- [x] #2 Rust CI and the Python test suite pass on main
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
PR #1 merged into main with a merge commit (7c08aee). Rust CI passed on main; Python suite run locally on main: 642 passed, 1 skipped.
<!-- SECTION:FINAL_SUMMARY:END -->
