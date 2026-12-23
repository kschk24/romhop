---
id: TASK-088.06
title: 'Downloads screen: queue, progress and finished games'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-23 01:07'
labels:
  - rust-gui
  - downloads-view
dependencies:
  - TASK-088.01
  - TASK-088.05
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
  - docs/superpowers/plans/2026-12-22-downloads-view.md
parent_task_id: TASK-088
priority: medium
ordinal: 204000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The full-screen view with the current game, Up next and Finished, opened with Show downloads in the footer. Plan task 6, spec 3.1, 3.5, 4.1 and 4.2.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md
Plan: docs/superpowers/plans/2026-12-22-downloads-view.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Show downloads opens the screen from everywhere; Hide downloads and Esc return to the previous screen
- [x] #2 Every state of spec 4.2 is shown with its exact text and matches the mockups at 1280x800 and 820x600
- [x] #3 Pause, Resume, Cancel, Move to top, Remove from queue, Remove all, Try again and Clear work
- [x] #4 Without room, Show downloads becomes an icon with a tooltip
- [x] #5 With 500 queued games only visible rows are drawn
- [x] #6 CHANGELOG.md Unreleased has an entry
- [x] #7 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built and reviewed (b047557..c7af311), pictures compared with the mockups. Only the full test run is open; it happens once at the end of the plan.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Downloads screen with all states, opened from the footer. Full run on 5f02cd0: 859 tests passed, 0 failed; clippy, fmt and core rule script clean.
<!-- SECTION:FINAL_SUMMARY:END -->
