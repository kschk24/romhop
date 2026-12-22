---
id: TASK-072.26
title: 'Rust GUI: persistent download queue with update barrier + HTTP range resume'
status: Done
assignee: []
created_date: '2026-12-21 14:27'
updated_date: '2026-12-22 01:25'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-p3
dependencies:
  - TASK-072.14
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
priority: medium
ordinal: 133000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Core-owned (romhop-core) persistent download queue. Update banner offers 'Queue update' while downloads run: the update is a barrier item in the queue; downloads added after it run after the updater restarts the app. Queue JSON persisted in the data dir; after restart it AUTO-RESUMES (toast 'Resumed N queued downloads', Cancel all available). Interrupted single-file downloads resume via HTTP Range (.part + sidecar with expected size and ETag/Last-Modified, Range + If-Range); multi-disc server zip bundles, non-206 answers and validator mismatch restart from zero. Decided in grilling 2026-12-21: Update button is blocked with a hint while downloads run; queued update auto-applies when items ahead are done. Mock-transport tests cover 206, 200-fallback, stale validator. CLI download keeps working without the queue.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 romhop-core exposes a persisted download queue (add, cancel, reorder-free FIFO, update barrier item); GUI and tray map events only
- [x] #2 Queue state persists across restart and auto-resumes; toast shows resumed count; Cancel all works
- [x] #3 Update banner: click blocked with hint while downloads run; 'Queue update' enqueues a barrier that triggers the updater when items ahead finish; downloads added later run after the restart
- [x] #4 Single-file download resumes with Range + If-Range from .part + sidecar; bundle, non-206 and stale validator restart from zero; mock-transport tests for each
- [x] #5 Tested against live RomM Range probe result (recorded in notes); cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->



## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21 live probe (romm.example.com, read-only): single-file rom GET /api/roms/{id}/content/{name} with Range bytes=0-99 -> 206, Content-Range 'bytes 0-99/11343593', ETag + Last-Modified present, Accept-Ranges implied. Multi-file bundle not probed (none in first 200 roms) -> treat as non-resumable. List API: created_at ISO, fs_size_bytes, release year at metadatum.first_release_date (ms epoch; top-level first_release_date is None).
<!-- SECTION:NOTES:END -->
