---
id: TASK-078
title: 'Rust GUI: disc-shaped tray status icon'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 03:23'
updated_date: '2026-12-22 06:42'
labels:
  - app-icon
dependencies: []
priority: low
ordinal: 159000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Replace the square tray icon in linux::icon() (crates/romhop-gui/src/platform/mod.rs) with a disc: a circle with a hole in the middle. Keep the sync status colors. Put the pixel logic in a pure disc_pixel(x, y, fill) helper so it can be unit-tested.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Pixels outside the circle are transparent
- [x] #2 Pixels inside the center hole are transparent
- [x] #3 CHANGELOG.md Unreleased section has one line for the tray icon
- [x] #4 Off, ok and busy use the designed tray_white/green/orange SVGs
- [x] #5 Error state has its own red disc icon
- [x] #6 Unit tests cover corner, center hole and ring pixels, and all four statuses differ
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Copy docs/design/tray_{white,green,orange}.svg to crates/romhop-gui/assets/tray/.
2. Rasterize them with resvg to 32x32 straight-alpha RGBA in linux::icon (off=white/grey, ok=green, busy=orange).
3. Error icon: no SVG given, user decides the red variant.
4. Unit tests: corner, hole, ring pixels; four statuses distinct. CHANGELOG line.
Replaces the procedural disc_pixel helper and blue rim (user supplied designed SVGs).
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Tray icon rasterized with resvg from designed SVGs (crates/romhop-gui/assets/tray); error is the orange SVG recolored #ed4245. Verified: cargo test -p romhop-gui, clippy, fmt. Not visually checked in a real tray.
<!-- SECTION:FINAL_SUMMARY:END -->
