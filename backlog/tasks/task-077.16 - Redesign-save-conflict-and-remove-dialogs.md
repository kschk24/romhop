---
id: TASK-077.16
title: 'Redesign: save conflict and remove dialogs'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.07
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 157000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Both dialogs can destroy data. They must say so, and the safe choice must be the easy one.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §13
Mockups: docs/design/screens/conflict-remove.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The conflict dialog names the file, shows both times, marks the newer one only when both are known, and says that the RomM save replaces the local file for good
- [ ] #2 Esc and closing the conflict dialog keep the local save; focus starts on that button
- [ ] #3 Remove shows the simple text when every game is in RomM and otherwise lists the local-only games and requires the checkbox
- [ ] #4 The remove button is red; focus starts on Cancel
- [ ] #5 If nothing was removed the dialog stays open with the reason; after a partial removal it lists what failed
- [ ] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
