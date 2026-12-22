---
id: TASK-072.19
title: 'Toast overlay: wrap, dismissable, not over content; unconfigured empty state'
status: Done
assignee: []
created_date: '2026-12-21 13:02'
updated_date: '2026-12-21 13:41'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-smoke-fixes
dependencies: []
parent_task_id: TASK-072
ordinal: 126000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Smoke 2026-12-21: sticky 'Library load failed: RomM URL not set…' toast is cut off, close x not reachable, sits over the setup-wizard button. Causes: double absolute positioning (shell.rs ~251 wrapper + ToastHost root activity.rs ~107); message div lacks flex_1/min_w_0 so text overflows and pushes x out; unconfigured state reported as error toast while gallery already shows the error inline without an action.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Toast positioned once (bottom-right above the bottom bar), never covers dialog/content buttons it can avoid; long messages wrap fully, x always visible and works
- [x] #2 Error toasts stay until dismissed (keep) but are dismissable
- [x] #3 When RomM URL/token not set, gallery shows an empty state with a Run setup wizard / Open Settings button and no error toast
- [x] #4 cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21: committed (toast top-right below header, wrap, empty state, Retry). Manual re-check pending. Worktree still has cargo-fmt-only changes in ~31 romhop-ui-model files (accidental, uncommitted; user to decide keep as style commit or discard).

2026-12-21: user manual recheck confirmed.
<!-- SECTION:NOTES:END -->
