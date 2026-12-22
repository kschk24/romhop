---
id: TASK-077.05
title: 'Redesign: footer with downloads, connection lamp and sync'
status: Done
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-22 04:26'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.04
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 146000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Downloads, lamp and sync share the space left of the bottom stripes. Every download state gets a fixed place, and a failed game is no longer hidden by the next one.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §8
Mockups: docs/design/screens/shell-states.svg, docs/design/screens/shell-busy.svg, docs/design/screens/shell-min-busy.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 All ten footer states of shell-states.svg render as drawn, including unknown size, queue, cancelling and queue left
- [x] #2 After a batch with failures the footer shows "1 failed, 4 downloaded" and Details opens Activity
- [x] #3 At 820 px nothing overlaps: numbers shorten in the order given in the spec, the lamp shows only its glyph
- [x] #4 Lamp and sync have a tooltip with host, last error or last message; the lamp opens Settings and sync toggles
- [x] #5 Texts and shortening rules are in the view-models with unit tests
- [x] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Footer per spec §8; failed games now logged to Activity; shared progress widget. Checked against mockups via screenshots. Reduced motion (077.02 AC10): GPUI with_animation renders a static first frame under reduce_motion, wired via Platform::reduced_motion at startup; not checked on a live desktop.
<!-- SECTION:FINAL_SUMMARY:END -->
