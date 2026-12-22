---
id: TASK-072.32
title: 'Covers: wire CoverLoader::with_options and disk thumbnail cache in gallery'
status: Done
assignee: []
created_date: '2026-12-22 01:03'
updated_date: '2026-12-22 01:12'
labels:
  - rust-gui-p3
dependencies:
  - TASK-072.31
references:
  - docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
parent_task_id: TASK-072
ordinal: 139000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
gallery.rs still calls CoverLoader::new(.., 600), so the WebP disk cache from TASK-072.24 is never used. Use with_options with the default byte budget and ThumbDisk. Spec: docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Gallery builds CoverLoader with byte budget and Some(ThumbDisk) under ~/.cache/romhop/thumbs
- [x] #2 Thumbnails persist across restarts (test at core/loader level); fmt, clippy -D warnings, tests green
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Note: CoverLoader::new already defaulted to ThumbDisk::default_location, so the disk cache was in use; the real gap was the 600-tile budget. Gallery now uses with_options(DEFAULT_MEM_BUDGET, ThumbDisk::default_location()); removed now-unused CoverLoader::new + COVER_CACHE. Persistence covered by existing tests/covers.rs disk_thumbnail_skips_source_and_is_replaced_when_cover_url_changes.
<!-- SECTION:NOTES:END -->
