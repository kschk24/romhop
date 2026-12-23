---
id: TASK-072
title: 'Rust GUI Phase 2: GPUI screens (swarm run)'
status: In Progress
assignee: []
created_date: '2026-12-21 02:24'
updated_date: '2026-12-23 01:33'
labels:
  - rust-rewrite
  - rust-gui
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
priority: medium
ordinal: 100000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build the Rust GPUI GUI (spec §6 Phase 2, screens 2-12; decisions in spec §11, grilled 2026-12-21). Linux first, Windows deferred behind a Platform trait. One swarm run: orchestrator builds the seam (ui-model crate, shell, theme, widget stubs, e2e test), then one unit per screen. Parent of the subtasks below; dependencies wire the order.
<!-- SECTION:DESCRIPTION:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-22 status: open subtasks .14 .18 .24 .33; all other subtasks Done. What is missing is noted on each.
<!-- SECTION:NOTES:END -->
