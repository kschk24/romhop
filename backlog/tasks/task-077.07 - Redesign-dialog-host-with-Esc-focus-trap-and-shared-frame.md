---
id: TASK-077.07
title: 'Redesign: dialog host with Esc, focus trap and shared frame'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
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
- [ ] #1 Focus moves into a dialog on open, Tab and Shift+Tab stay inside, and focus returns to the opening control on close
- [ ] #2 Esc runs the dialog's cancel action; it does nothing while the dialog saves or removes; a click on the backdrop does nothing
- [ ] #3 The backdrop dims everything except the stripes; window controls stay usable
- [ ] #4 At 820x600 no dialog exceeds its limits: the body scrolls, title and buttons stay visible
- [ ] #5 The next queued dialog opens after the first one closes
- [ ] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
