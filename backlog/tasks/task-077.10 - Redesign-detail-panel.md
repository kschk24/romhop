---
id: TASK-077.10
title: 'Redesign: detail panel'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.03
  - TASK-077.04
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 151000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Compact panel with a close button, fields in columns, a scrolling body and full-width actions.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §7
Mockups: docs/design/screens/gallery.svg, docs/design/screens/gallery-min.svg, docs/design/screens/detail-states.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The panel matches gallery.svg and detail-states.svg for not local, local, loading, failed, no summary and expanded summary
- [ ] #2 At 820x600 the body scrolls and all actions stay visible
- [ ] #3 Try again reloads the details after a failure
- [ ] #4 Show more appears only above 10 lines at the new width (CHARS_PER_LINE adapted, tests updated)
- [ ] #5 Esc closes the panel when focus is inside
- [ ] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
