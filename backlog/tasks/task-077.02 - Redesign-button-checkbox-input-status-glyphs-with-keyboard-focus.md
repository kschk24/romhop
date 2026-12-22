---
id: TASK-077.02
title: 'Redesign: button, checkbox, input, status glyphs with keyboard focus'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.01
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: high
ordinal: 143000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
widgets::button has no focus style, and buttons, checkboxes and tiles cannot be reached by keyboard. Rebuild the basic widgets once so every screen inherits the behavior.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §4.1–4.4, 4.6–4.8
Mockups: docs/design/screens/widgets.svg, docs/design/screens/widgets-light.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Button has the kinds Primary, Secondary, Danger and Ghost with default, hover, focus, pressed and disabled looks as in the mockup; no opacity is used for disabled
- [ ] #2 Tab reaches every enabled button, checkbox and input; keyboard focus shows the ring and a mouse click does not
- [ ] #3 Enter and Space activate the focused button and checkbox
- [ ] #4 A disabled button is skipped by Tab and ignores clicks
- [ ] #5 The checkbox label is part of the click target and the check mark is a drawn path
- [ ] #6 Text input supports error (with message) and disabled; search inputs have a clear button
- [ ] #7 Status glyphs Off, Busy, Ok and Error have four different shapes
- [ ] #8 Truncated text can show its full value in a tooltip
- [ ] #9 Controls set role and accessible name
- [ ] #10 With reduced motion on, busy dots and progress stand still; the value comes from Platform::reduced_motion(), false if unknown
- [ ] #11 All call sites use the new API; the old button(primary: bool) and button_disabled are gone
- [ ] #12 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
