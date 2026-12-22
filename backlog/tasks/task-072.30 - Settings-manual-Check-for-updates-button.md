---
id: TASK-072.30
title: 'Settings: manual Check for updates button'
status: Done
assignee: []
created_date: '2026-12-22 01:03'
updated_date: '2026-12-22 01:08'
labels:
  - rust-gui-p3
dependencies:
  - TASK-072.29
references:
  - docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
parent_task_id: TASK-072
ordinal: 137000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-072.14 AC#7 left this out. Add a button in Settings that runs the existing update check and shows the banner. Spec: docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Settings has Check for updates; result shows the banner, up-to-date or failure as toast
- [x] #2 Logic in UpdateVm with test; fmt, clippy -D warnings, tests green
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
AppEvent::UpdateCheckRequested from Settings button; UpdateVm::begin_manual_check/take_manual_outcome; UpdateBanner turns outcome into activity toast. GUI click not manually smoked.
<!-- SECTION:NOTES:END -->
