---
id: TASK-072.02
title: 'Rust GUI: gallery + covers (virtualized grid, filters, ribbon)'
status: Done
assignee: []
created_date: '2026-12-21 02:24'
updated_date: '2026-12-21 03:49'
labels:
  - rust-rewrite
  - rust-gui
dependencies:
  - TASK-072.01
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
priority: high
ordinal: 102000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Library gallery: virtualized cover grid, filter bar, platform pill, downloaded ribbon, selection across platforms, covers via path_cover_small (folds in TASK-069) decoded + downscaled off-thread, bounded LRU, never full-res in memory. Ported from Python GUI tests (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Grid virtualizes 10k+ tiles
- [ ] #2 Selection persists across platform switches
- [ ] #3 Cover decode off-thread, downscaled to ~2x tile, bounded cache
- [ ] #4 Ported behaviour tests pass against fakes
<!-- AC:END -->
