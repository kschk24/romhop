---
id: TASK-085.06
title: 'Core: extract multi-disc bundles from disk'
status: To Do
assignee: []
created_date: '2026-12-22 08:22'
updated_date: '2026-12-22 08:23'
labels:
  - core-review-fixes
dependencies:
  - TASK-085.01
  - TASK-085.05
references:
  - docs/superpowers/plans/2026-12-22-core-review-fixes.md
parent_task_id: TASK-085
priority: high
ordinal: 106
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
download.rs reads the whole multi-disc zip and every extracted file into memory, so large games can exhaust RAM on a Steam Deck. Stream entries from the .part file into a temporary game folder, then rename it into place.

Plan: docs/superpowers/plans/2026-12-22-core-review-fixes.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Memory use does not grow with bundle size
- [ ] #2 A failed extraction leaves no partial game and does not damage an existing one
- [ ] #3 The resulting folder, .m3u and noload.txt are the same as before
- [ ] #4 Unsafe entry names are still rejected or reduced to their base name
<!-- AC:END -->
