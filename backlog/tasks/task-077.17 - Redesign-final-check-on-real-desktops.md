---
id: TASK-077.17
title: 'Redesign: final check on real desktops'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 16:09'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.05
  - TASK-077.06
  - TASK-077.09
  - TASK-077.10
  - TASK-077.12
  - TASK-077.13
  - TASK-077.14
  - TASK-077.15
  - TASK-077.16
  - TASK-073
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 158000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Unit tests cannot judge looks, focus order or compositor behavior. One pass over the finished app against the mockups. TASK-072.14 AC #14 (IME, memory) can be done in the same session.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §14
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every inventory line is checked in the running app against its mockup or rule; deviations are fixed or filed as tasks
- [x] #2 Every action can be done by keyboard only, with visible focus everywhere
- [x] #3 All six themes checked; at 820x600 nothing is clipped or overlaps
- [x] #4 Reduced motion checked
- [x] #5 CHANGELOG Unreleased describes the redesign and the behavior changes from spec §2
- [x] #6 Checked on KDE Wayland, X11 and Hyprland
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
The Windows check moved to TASK-084.13, because the GUI does not build on Windows yet.

Desktop check started 2026-12-22 on branch fix/core-review-findings (9dd0fc6), scratch profile /tmp/rh-desk.

2026-12-22: user ran the desktop check and reported all passes done, no deviations (user report, not observed by agent). 606 tests and clippy -D warnings clean. AC5: user had approved the changelog text.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Desktop check of the redesign passed per user report on fix/core-review-findings (9dd0fc6). No code changes, no deviations filed.
<!-- SECTION:FINAL_SUMMARY:END -->
