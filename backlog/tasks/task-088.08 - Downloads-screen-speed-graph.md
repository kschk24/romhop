---
id: TASK-088.08
title: 'Downloads screen: speed graph'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-23 01:07'
labels:
  - rust-gui
  - downloads-view
dependencies:
  - TASK-088.06
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
  - docs/superpowers/plans/2026-12-22-downloads-view.md
parent_task_id: TASK-088
priority: medium
ordinal: 206000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Speed over the last 5 minutes across all games in the top card, with average and peak. Plan task 8, spec 3.7 and 4.1.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md
Plan: docs/superpowers/plans/2026-12-22-downloads-view.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The graph shows the last 5 minutes across all games and starts empty with each start of romhop
- [x] #2 Current, average and peak speed are shown; the labels shorten below 1000 px window width
- [x] #3 A hanging download shows zero speed on the open screen
- [x] #4 The graph has an accessible label with the current speed
- [x] #5 CHANGELOG.md Unreleased has an entry
- [x] #6 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Speed graph of the last 5 minutes with current, average and peak speed. Full run on 5f02cd0: 859 tests passed, 0 failed; clippy, fmt and core rule script clean.
<!-- SECTION:FINAL_SUMMARY:END -->
