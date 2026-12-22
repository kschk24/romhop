---
id: TASK-088.06
title: 'Downloads screen: queue, progress and finished games'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-22 22:45'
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
- [ ] #1 Show downloads opens the screen from everywhere; Hide downloads and Esc return to the previous screen
- [ ] #2 Every state of spec 4.2 is shown with its exact text and matches the mockups at 1280x800 and 820x600
- [ ] #3 Pause, Resume, Cancel, Move to top, Remove from queue, Remove all, Try again and Clear work
- [ ] #4 Without room, Show downloads becomes an icon with a tooltip
- [ ] #5 With 500 queued games only visible rows are drawn
- [ ] #6 CHANGELOG.md Unreleased has an entry
- [ ] #7 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->
