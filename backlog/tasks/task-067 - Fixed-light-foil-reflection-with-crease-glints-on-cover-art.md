---
id: TASK-067
title: Fixed-light foil reflection with crease glints on cover art
status: Done
assignee:
  - '@claude'
created_date: '2026-06-26 00:09'
updated_date: '2026-06-26 00:14'
labels:
  - cover-texture
  - gui
dependencies:
  - TASK-066
ordinal: 88000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Replace TiltCover's cursor-tracked sheen with a reflection from one FIXED light direction whose strength is driven by tilt angle, and glint brighter on the foil's creases to fake depth.

Design spec: docs/superpowers/specs/2026-06-26-foil-reflection-crease-glints-design.md
Implementation plan: docs/superpowers/plans/2026-06-26-foil-reflection-crease-glints.md

Builds on TASK-066 (hover tilt + glare). Feedback that drove this: glare still read as a cursor spotlight; it should come from a fixed light and change with tilt angle; and the foil's folds should glint brighter for depth.

Approach (locked): new texture.foil_sheen_mask(w,h,light) derives a static grayscale crease-glint map from the foil PNG once (Sobel over a ~128px downscaled height map, pure Python, no numpy). TiltCover gains LIGHT_DIR=(-0.6,-0.8); paintEvent drops the cursor spotlight and, while tilted, paints (1) a broad highlight band anchored to the light side with gain = SHEEN_BASE + SHEEN_GAIN*dot(tilt,LIGHT_DIR), and (2) the sheen mask through the same 3D transform (Plus blend, opacity scaled by gain) so creases sparkle and turn with the art. Glints hover-gated; graceful fallback (band only) when texture missing.

Scope: library grid covers only. No config knob (constants only). Detail panel out. Experimental branch experimental/cover-texture.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Glare originates from fixed LIGHT_DIR; moving cursor within a tile changes tilt but the highlight stays anchored to the light, no longer a spotlight under the cursor
- [ ] #2 Highlight strength scales with tilt-vs-light alignment: brighter facing the light, dimmer facing away, gone at rest (factor 0)
- [ ] #3 A sheen mask is derived once from the foil texture (Sobel, downscaled, no numpy) and the reflection is visibly brighter on creases than on flat areas
- [ ] #4 Crease glints are painted through the same 3D transform and clipped to the tilted art quad
- [ ] #5 No new dependency, no config knob, library covers only; graceful fallback (band only) when the foil texture is unavailable
- [ ] #6 Full test suite passes; new tests cover foil_sheen_mask variation and the fixed-light tilt behavior
<!-- AC:END -->
