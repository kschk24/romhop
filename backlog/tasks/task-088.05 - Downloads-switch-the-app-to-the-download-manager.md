---
id: TASK-088.05
title: 'Downloads: switch the app to the download manager'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-23 01:07'
labels:
  - rust-gui
  - downloads-view
dependencies:
  - TASK-088.04
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
  - docs/superpowers/plans/2026-12-22-downloads-view.md
parent_task_id: TASK-088
priority: high
ordinal: 203000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Footer, tray, update banner, gallery and detail panel read the manager's state, and the old queue code goes away in the same step. Plan task 5, spec 3.6, 4.4, 5 and 5.4.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md
Plan: docs/superpowers/plans/2026-12-22-downloads-view.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Footer, tray and update banner show every state of the manager, paused and stopped included
- [x] #2 Games selected while a download runs can be added from the footer
- [x] #3 While the queue is paused or stopped, the banner offers Update at once and the queue is kept
- [x] #4 After a failed queued install the games go on, and a later successful retry waits for Restart now
- [x] #5 The old queue runner, its events and item_cancel are gone from the code
- [x] #6 CHANGELOG.md Unreleased has an entry
- [x] #7 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built and reviewed (a181220..228b35a). Only the full test run is open; it happens once at the end of the plan.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Footer, tray and update banner run on the core download manager; the old queue runner is gone. Full run on 5f02cd0: 859 tests passed, 0 failed; clippy, fmt and core rule script clean.
<!-- SECTION:FINAL_SUMMARY:END -->
