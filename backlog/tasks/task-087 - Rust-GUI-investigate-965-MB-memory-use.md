---
id: TASK-087
title: 'Rust GUI: investigate 965 MB memory use'
status: Done
assignee: []
created_date: '2026-12-22 16:12'
updated_date: '2026-12-22 16:22'
labels:
  - rust-rewrite
  - rust-gui
dependencies: []
priority: high
ordinal: 196000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Release build showed 965488 KB RSS after 30 minutes of the desktop check (KDE Wayland, scratch profile). Lower memory use was a reason for the Rust rewrite. Find out what holds the memory and fix it or record why it is expected.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Memory use is broken down by source with measurements
- [x] #2 Root cause of the large share is identified and reproducible
- [x] #3 Fixed with before/after numbers, or recorded as expected and accepted by the user
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Break down memory of the running process. 2. Isolate the source with offline/online fresh starts. 3. Fix, measure. 4. Retest memory after 30 min of use.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-22: before: fresh start 553 MB RSS, 965 MB after 30 min of use (13+ full ~64 MB glibc arenas). Offline with cached library and 92 covers: 220 MB, so covers and GPU driver were not it. Cause: RommClient::list_roms built an untyped serde_json::Value tree of the whole page and cloned its items subtree; glibc kept the freed blocks. Fix: typed RomPage / Vec<RawRom> parsing. After: 228 MB RSS, peak 254 MB (3 runs). Open: in-use figure.

2026-12-22: user closed the task. In-use memory after the fix was not remeasured (before: 965 MB after 30 min).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
list_roms now parses rom pages into typed structs instead of an untyped serde_json::Value tree. Fresh-start RSS 553 MB -> 228 MB (3 runs, live fetch). 606 tests and clippy -D warnings pass. In-use figure not remeasured.
<!-- SECTION:FINAL_SUMMARY:END -->
