---
id: TASK-072.24
title: Covers reload when revisiting a platform
status: Done
assignee: []
created_date: '2026-12-21 13:38'
updated_date: '2026-12-23 01:33'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-p3
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
ordinal: 131000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Smoke 2026-12-21: after switching platforms and coming back, already-seen covers load in again. Disk cache works (885 files / 60 MB in cache/romhop/covers). Causes: (1) in-memory LRU COVER_CACHE=600 decoded thumbnails (gallery.rs ~25), each 2x tile 300x400 RGBA ~480 KB (~290 MB) -> evicted after >600 viewed; revisit = disk read + full decode + resize_to_fill again (covers.rs thumbnail). (2) dev builds compile the image crate unoptimized -> decode ~10-30x slower, so the reload is visible under cargo run.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Dev profile builds dependencies optimized ([profile.dev.package."*"] opt-level = 2 or similar) so decode speed in cargo run is close to release
- [x] #2 Downscaled thumbnails persisted on disk (e.g. covers/<id>.thumb, raw BGRA or small PNG at 2x tile) so a revisit skips full decode; invalidated when the source cover changes
- [x] #3 Memory cache budget by bytes rather than count, sized so one platform's visible+scrolled covers stay resident; documented choice
- [ ] #4 Measured before/after (time to repaint a revisited platform, release + dev) in notes; cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
AC#1 done in TASK-072.33 (decode 155 -> 13 ms/cover in dev). AC#2/#3 shipped (ThumbDisk, byte budget). AC#4 left open: only decode time measured, not time-to-repaint of a revisited platform (needs GUI).

2026-12-22 missing: only AC#4. Time to repaint a revisited platform, release and dev, measured in the running GUI. Code is in.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent. AC #4 stays unticked: no time-to-repaint numbers were recorded.
<!-- SECTION:FINAL_SUMMARY:END -->
