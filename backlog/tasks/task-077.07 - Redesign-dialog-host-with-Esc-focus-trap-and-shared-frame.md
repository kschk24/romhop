---
id: TASK-077.07
title: 'Redesign: dialog host with Esc, focus trap and shared frame'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 03:08'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.04
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: high
ordinal: 148000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Dialogs ignore Esc, let Tab leave into the page behind and have no height limit. One host fixes this for all five dialogs.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §5.6
Mockups: docs/design/screens/shell-dialog.svg, docs/design/screens/upload-min.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Focus moves into a dialog on open, Tab and Shift+Tab stay inside, and focus returns to the opening control on close
- [x] #2 Esc runs the dialog's cancel action; it does nothing while the dialog saves or removes; a click on the backdrop does nothing
- [x] #3 The backdrop dims everything except the stripes; window controls stay usable
- [x] #4 At 820x600 no dialog exceeds its limits: the body scrolls, title and buttons stay visible
- [x] #5 The next queued dialog opens after the first one closes
- [x] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
widgets/dialog.rs is the frame, shell.rs the host. Verified by tests/keyboard.rs (focus trap, Esc, backdrop click, queue, focus return) and headless screenshots at 1280x800 and 820x600. AC2 'nothing while saving/removing' verified by reading the cancel() guards, no test. Deviation: the first control gets the focus, the mockup draws the ring on the main action.

AC3: there are no in-app window controls yet (TASK-073); they must stay above or outside the scrim.
<!-- SECTION:NOTES:END -->
