---
id: TASK-088.05
title: 'Downloads: switch the app to the download manager'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-22 22:17'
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
- [ ] #1 Footer, tray and update banner show every state of the manager, paused and stopped included
- [ ] #2 Games selected while a download runs can be added from the footer
- [ ] #3 While the queue is paused or stopped, the banner offers Update at once and the queue is kept
- [ ] #4 After a failed queued install the games go on, and a later successful retry waits for Restart now
- [ ] #5 The old queue runner, its events and item_cancel are gone from the code
- [ ] #6 CHANGELOG.md Unreleased has an entry
- [ ] #7 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->
