---
id: TASK-088.01
title: 'Downloads: mockups for every state'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-22 22:03'
labels:
  - rust-gui
  - downloads-view
dependencies: []
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
  - docs/superpowers/plans/2026-12-22-downloads-view.md
parent_task_id: TASK-088
priority: medium
ordinal: 199000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Drawings of the approved layout and all its states, made with the mockup kit, so the screen is built against approved pictures. Plan task 1, spec sections 4.1, 4.2 and 4.4.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md
Plan: docs/superpowers/plans/2026-12-22-downloads-view.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 downloads.svg, downloads-min.svg, downloads-light.svg and downloads-states.svg come out of build.py
- [x] #2 Every state of spec 4.2 and every footer row of 4.4 is drawn, the footer also at 820 px
- [x] #3 build.py reports 0 failing contrast pairs and changes no other SVG
- [x] #4 The user approved the new states
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Drawn in 9c6c68c and reviewed. Waiting for the user's approval of the new states.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Downloads screen, all its states and the new footer are drawn at 1280 and 820 px, dark and light. The user approved them with three small changes (folder text, 4-line limit for long problems, full failure text in the footer), which are in. Commits 9c6c68c, 7c171be.
<!-- SECTION:FINAL_SUMMARY:END -->
