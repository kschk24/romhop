---
id: TASK-077.12
title: 'Redesign: theme picker for moss, charcoal and espresso'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.11
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 153000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Settings.theme exists but is neither saved nor shown, so charcoal and espresso cannot be used.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §9.3
Mockups: docs/design/screens/settings.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 theme is a schema choice field (moss, charcoal, espresso; default moss) that survives a restart
- [ ] #2 A settings.ini without the key or with an unknown value loads as moss
- [ ] #3 Three preview cards use each family's own tokens in the active light or dark mode; the set card has border, check mark and bold name
- [ ] #4 The cards are one tab stop and Left and Right move
- [ ] #5 Save changes the whole window at once, with System, Light and Dark
- [ ] #6 romhop config set theme espresso works and an invalid name is rejected
- [ ] #7 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
