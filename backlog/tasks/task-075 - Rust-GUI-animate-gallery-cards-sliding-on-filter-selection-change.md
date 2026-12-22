---
id: TASK-075
title: 'Rust GUI: animate gallery cards sliding on filter/selection change'
status: In Progress
assignee: []
created_date: '2026-12-21 12:00'
updated_date: '2026-12-22 07:22'
labels:
  - rust-rewrite
  - gui
dependencies: []
ordinal: 119000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When the visible gallery set changes (platform/filter/search change, selection change), cards slide smoothly to their new grid positions instead of jumping. Cards entering fade/slide in, cards leaving fade out.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Cards animate from old to new grid position on layout change
- [ ] #2 Entering/leaving cards fade in/out
- [x] #3 Animation short (~150-250 ms), eased, no input lag
- [ ] #4 Stays smooth with a large library (hundreds of cards)
- [x] #5 Respects a reduced-motion setting / can be turned off
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Pure transition math in romhop-ui-model/src/vm/motion.rs (old slot -> new slot, enter/leave), tested.
2. GalleryView: record what changed the layout, snapshot last painted order, drive one 200ms ease-out clock; skip under reduce_motion.
3. motion_for(change) policy: which changes slide, fade or stay instant (author: user).
4. Update redesign spec 4.8 and CHANGELOG Unreleased; manual smoke.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented in vm/motion.rs + gallery.rs: all layout changes slide (incl. search). Added on request: detail panel slide-in on open (no exit animation). clippy and ui-model/gui tests pass. AC 1, 2, 4 await manual visual smoke.

Duration raised 200 -> 300 ms on user request, above the ~150-250 ms in AC 3.
<!-- SECTION:NOTES:END -->
