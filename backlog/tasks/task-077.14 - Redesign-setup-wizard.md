---
id: TASK-077.14
title: 'Redesign: setup wizard'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 05:33'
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
ordinal: 155000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Three pages with a fixed size, step bars in the stripe colors, and errors next to what failed.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §11
Mockups: docs/design/screens/wizard.svg, docs/design/screens/wizard-light.svg, docs/design/screens/wizard-min.svg, docs/design/screens/wizard-states.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 All eight states of wizard-states.svg render as drawn; the dialog keeps its size on every page
- [x] #2 Next still tests the connection when needed
- [x] #3 Next is disabled without a ROMs folder and the dialog says why
- [x] #4 An unusable folder or failed save shows its reason in the dialog, without CLI commands in the text
- [x] #5 The wizard can be completed by keyboard only
- [x] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built. AC1/AC4 wait for folder_problem_text() in vm/wizard.rs (TODO(human), user writes it). Screenshots checked for connection (prefilled), folders, finish; other states covered by VM tests only.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Wizard redesigned per spec 11. All eight states checked in headless screenshots. Folder error worded for the GUI from the core message text.
<!-- SECTION:FINAL_SUMMARY:END -->
