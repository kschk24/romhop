---
id: TASK-066
title: Hover tilt + glare on library cover art
status: Done
assignee:
  - '@claude'
created_date: '2026-06-25 21:46'
updated_date: '2026-06-25 21:52'
labels:
  - cover-texture
  - gui
dependencies:
  - TASK-065
ordinal: 87000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On mouse-over a library cover tilts subtly in 3D toward the cursor (~7 deg) with a soft radial glare that tracks the cursor, replacing the old hover darken scrim. Builds on the plastic-texture overlay (TASK-065) to make covers feel like glossy physical cards.

Design spec: docs/superpowers/specs/2026-06-25-cover-hover-tilt-glare-design.md
Implementation plan: docs/superpowers/plans/2026-06-25-cover-hover-tilt-glare.md

Approach (locked): new src/romhop/gui/tilt_cover.py TiltCover(QWidget) replaces the cover QLabel in each grid tile. Paints the already-textured cover pixmap through a 3D QTransform.rotate(axis) and overlays a QRadialGradient sheen clipped to the tilted art quad. Mouse tracking drives tilt+glare instantly while hovering; a QVariantAnimation eases them back to flat (~160ms) on leave. TiltCover mirrors the QLabel surface (setPixmap/pixmap) and stays parent of the badge children, so library_view changes are minimal. The hover name overlay (#TileNameOverlay) scrim is lightened (0.62 -> 0.30) so the glare reads through; texture.py and _place_cover are unchanged.

Scope: library grid tiles only. No config knob (plain constants MAX_TILT_DEG=7, GLARE_RADIUS_FRAC=0.6, RETURN_MS=160). Experimental branch experimental/cover-texture. Detail panel out of scope.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 New gui/tilt_cover.py TiltCover(QWidget) exposes setPixmap(QPixmap) and pixmap() so it drops in for the cover QLabel
- [x] #2 On hover the cover tilts in 3D toward the cursor, max ~7 deg, following cursor position instantly
- [x] #3 A soft radial white glare centered under the cursor is drawn over the art, clipped to the tilted art quad so it never spills past the cover, and its strength scales with tilt
- [x] #4 On leave, tilt and glare ease smoothly back to flat (~160ms) via QVariantAnimation
- [x] #5 Old full-cover darken scrim is gone; the hover name overlay (#TileNameOverlay) uses a lighter scrim so the glare reads through and the name stays readable
- [x] #6 DOWNLOADED ribbon, platform pill, and selection checkbox still render on top in their existing positions
- [x] #7 Null/missing pixmap renders nothing and never raises; texture.py and LibraryView._place_cover are unchanged
- [x] #8 pytest-qt tests: setPixmap/pixmap roundtrip; enter sets full tilt, leave animates to zero, mouse-move updates hover pos; paintEvent renders without crashing at neutral and hovered states; glare lightens a black cover under the cursor; LibraryView builds covers as TiltCover
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Full plan: docs/superpowers/plans/2026-06-25-cover-hover-tilt-glare.md

4 tasks (TDD, bite-sized):
- Task 1: new gui/tilt_cover.py TiltCover -- setPixmap/pixmap, 3D tilt paint, enter/leave/mouseMove, QVariantAnimation return + tests/test_gui_tilt_cover.py
- Task 2: radial glare sheen in paintEvent, clipped to tilted art quad, alpha scaled by tilt factor + tests
- Task 3: swap cover QLabel -> TiltCover in LibraryView (retype _cover_labels, drop setAlignment) + lighten #TileNameOverlay scrim 0.62->0.30 in base.qss + integration test
- Task 4: full suite + manual GUI smoke + CHANGELOG Unreleased
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented TiltCover(QWidget) in gui/tilt_cover.py: setPixmap/pixmap surface, 3D QTransform tilt (MAX_TILT_DEG=7), QRadialGradient glare clipped to tilted quad (GLARE_ALPHA=110), QVariantAnimation return (RETURN_MS=160). Swapped QLabel→TiltCover in library_view._populate; dropped setAlignment call. Lightened #TileNameOverlay scrim 0.62→0.30. 8 new tests in test_gui_tilt_cover.py + 1 integration test in test_gui_views.py. Full suite: 662 passed, 1 skipped. 3 commits on experimental/cover-texture.
<!-- SECTION:NOTES:END -->
