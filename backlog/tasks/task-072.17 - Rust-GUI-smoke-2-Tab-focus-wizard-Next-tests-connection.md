---
id: TASK-072.17
title: 'Rust GUI smoke 2: Tab focus + wizard Next tests connection'
status: Done
assignee: []
created_date: '2026-12-21 12:58'
updated_date: '2026-12-21 13:41'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-smoke-fixes
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
ordinal: 124000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the user's second manual smoke (2026-12-21, real services). RetroArch 'not found' was a test-setup artifact (XDG_CONFIG_HOME isolated -> retroarch.cfg not found; same in Python), not a bug.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Tab / Shift-Tab move focus between text inputs (and buttons where gpui allows) in the setup wizard, settings form and any other dialog with text fields
- [x] #2 Wizard: clicking Next while the connection is untested runs the connection test; on success it advances (button turns primary/blue); on failure it stays and shows the error inline
- [x] #3 Wizard shows a short visible notice of the test result (e.g. Connected to <host> / error text)
- [x] #4 Pure logic (focus order, next-click state transition) in romhop-ui-model with unit tests; cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21: f9e4d92 (not pushed), 361 tests pass. Tab via gpui tab_stop + TabNext/TabPrev actions in TextInput key context (focus_next/prev); buttons not tab stops; dialogs not focus-trapped (Tab may leak to gallery search behind modal). Wizard NextAction state machine in vm/wizard.rs. Manual re-check pending for AC1-3.

2026-12-21: user manual recheck confirmed.
<!-- SECTION:NOTES:END -->
