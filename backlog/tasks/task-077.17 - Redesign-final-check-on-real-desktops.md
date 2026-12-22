---
id: TASK-077.17
title: 'Redesign: final check on real desktops'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.05
  - TASK-077.06
  - TASK-077.09
  - TASK-077.10
  - TASK-077.12
  - TASK-077.13
  - TASK-077.14
  - TASK-077.15
  - TASK-077.16
  - TASK-073
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 158000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Unit tests cannot judge looks, focus order or compositor behavior. One pass over the finished app against the mockups. TASK-072.14 AC #14 (IME, memory) can be done in the same session.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §14
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every inventory line is checked in the running app against its mockup or rule; deviations are fixed or filed as tasks
- [ ] #2 Every action can be done by keyboard only, with visible focus everywhere
- [ ] #3 All six themes checked; at 820x600 nothing is clipped or overlaps
- [ ] #4 Checked on KDE Wayland, X11, Hyprland and Windows
- [ ] #5 Reduced motion checked
- [ ] #6 CHANGELOG Unreleased describes the redesign and the behavior changes from spec §2
<!-- AC:END -->
