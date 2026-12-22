---
id: TASK-065
title: 'Experimental: plastic-texture overlay on library cover art'
status: Done
assignee:
  - '@kschk24'
created_date: '2026-06-25 21:12'
updated_date: '2026-06-25 21:19'
labels:
  - cover-texture
  - gui
dependencies: []
references:
  - docs/superpowers/plans/2026-06-25-cover-texture-overlay.md
ordinal: 86000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Overlay an acquired plastic-wrap texture over every game cover in the library grid for a shrink-wrapped look. Existing per-tile chrome (DOWNLOADED banner, platform pill, selection checkbox, hover name overlay) must render ON TOP of the texture, unchanged.

Design spec: docs/superpowers/specs/2026-06-25-cover-texture-overlay-design.md

Approach (locked): bake texture into the cover QPixmap before setPixmap. Chrome are child widgets of the Cover label (raised via raise_()), so they land on top automatically. Native Qt CompositionMode_HardLight at 40% opacity, texture stretched to each cover's exact WxH. No Pillow at runtime.

Seam: new src/romhop/gui/texture.py exposing apply_cover_texture(pixmap)->pixmap; texture QImage lazily cached from assets/cover_texture.png (theme.py asset-load pattern). Hook at LibraryView._place_cover, passing the pixmap through apply_cover_texture before caching in _pixmap_cache and setPixmap, so the composited pixmap is cached and reused.

Scope: library grid tiles only. Detail panel / screenshots out of scope. No config knob (plain constants). Experimental branch experimental/cover-texture off main; packaging force-include left for later.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 texture.py provides apply_cover_texture(pixmap) that composites the bundled texture over the cover via Qt CompositionMode_HardLight at 0.40 opacity, stretched to the cover's exact size
- [x] #2 Texture QImage is loaded once and cached at module level from src/romhop/gui/assets/cover_texture.png
- [x] #3 Missing or unreadable texture asset makes apply_cover_texture return the input cover unchanged; GUI never raises (mirrors theme fallback invariant)
- [x] #4 LibraryView._place_cover routes the incoming pixmap through apply_cover_texture before storing in _pixmap_cache and calling setPixmap; the composited pixmap is what gets cached
- [x] #5 DOWNLOADED banner, platform pill, selection checkbox, and hover name overlay all render on top of the textured cover, visually unchanged
- [x] #6 Placeholder tiles (before real art loads) stay plain (no texture)
- [x] #7 pytest-qt tests: apply_cover_texture returns non-null same-size pixmap differing from input; missing-asset path returns input unchanged; _place_cover caches the composited pixmap
<!-- AC:END -->



## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Full implementation plan: docs/superpowers/plans/2026-06-25-cover-texture-overlay.md

4 tasks (TDD, bite-sized):
- Task 0: branch experimental/cover-texture + bundle assets/cover_texture.png
- Task 1: new gui/texture.py apply_cover_texture (Hard Light 0.40, stretched, lazy cache, missing-asset fallback) + tests/test_gui_texture.py
- Task 2: hook apply_cover_texture into LibraryView._place_cover; composited pixmap cached + tests in test_gui_views.py
- Task 3: full suite + manual GUI smoke + CHANGELOG Unreleased
<!-- SECTION:PLAN:END -->
