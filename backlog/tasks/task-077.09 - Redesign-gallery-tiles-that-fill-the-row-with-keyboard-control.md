---
id: TASK-077.09
title: 'Redesign: gallery tiles that fill the row, with keyboard control'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.08
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 150000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Tiles grow so a row always fills the panel, and the grid becomes usable without a mouse.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §6.2–6.4
Mockups: docs/design/screens/gallery.svg, docs/design/screens/gallery-wide.svg, docs/design/screens/gallery-light.svg, docs/design/screens/gallery-states.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Tiles fill the row at every window width from 820 px, keep 3:4 covers, and relayout on resize and when the detail panel opens
- [ ] #2 Platform badge, Downloaded badge, selected, hover, focus, cover loading and no cover match gallery-states.svg
- [ ] #3 The grid is one tab stop; arrows, Home, End, Page Up and Page Down move, Enter opens details, Space toggles, Shift+Space selects a range
- [ ] #4 The focused tile scrolls into view and focus survives a filter change
- [ ] #5 Clicking a tile opens details and only the checkbox selects, as before
- [ ] #6 Truncated names have a tooltip; the scrollbar shows
- [ ] #7 Movement logic is unit tested
- [ ] #8 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
