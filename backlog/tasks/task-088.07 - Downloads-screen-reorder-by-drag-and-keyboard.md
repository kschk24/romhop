---
id: TASK-088.07
title: 'Downloads screen: reorder by drag and keyboard'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-23 01:33'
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
ordinal: 205000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The main reason for the screen: users decide what downloads next. Plan task 7, spec 3.2 and 4.3.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md
Plan: docs/superpowers/plans/2026-12-22-downloads-view.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A row can be dragged to a new place; a line shows where it lands and the list scrolls near its edges
- [x] #2 Alt+Up, Alt+Down and Alt+Home move the focused row, Delete removes it, and the focus stays in the list
- [x] #3 Esc, a drop outside, or a drop after the game started or left the queue changes nothing
- [x] #4 The user checked drag and drop by hand on KDE Plasma (Wayland)
- [x] #5 CHANGELOG.md Unreleased has an entry
- [x] #6 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
- [x] #7 Dropped, clicked and removed rows slide to their place in 300 ms; keyboard moves and reduced motion change at once
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Full run on 5f02cd0: 859 tests passed, 0 failed; clippy, fmt and core rule script clean. Open: check by hand of drag and drop (#4).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent.
<!-- SECTION:FINAL_SUMMARY:END -->
