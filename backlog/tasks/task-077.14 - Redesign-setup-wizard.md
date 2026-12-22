---
id: TASK-077.14
title: 'Redesign: setup wizard'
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
- [ ] #1 All eight states of wizard-states.svg render as drawn; the dialog keeps its size on every page
- [ ] #2 Next still tests the connection when needed
- [ ] #3 Next is disabled without a ROMs folder and the dialog says why
- [ ] #4 An unusable folder or failed save shows its reason in the dialog, without CLI commands in the text
- [ ] #5 The wizard can be completed by keyboard only
- [ ] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
