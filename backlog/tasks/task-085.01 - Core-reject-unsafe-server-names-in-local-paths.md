---
id: TASK-085.01
title: 'Core: reject unsafe server names in local paths'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:22'
updated_date: '2026-12-23 01:33'
labels:
  - core-review-fixes
dependencies: []
references:
  - docs/superpowers/plans/2026-12-22-core-review-fixes.md
parent_task_id: TASK-085
priority: high
ordinal: 101
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Names sent by the RomM server (file_name, emulator, platform_slug) are joined into local paths unchecked in pull.rs and download.rs, so a bad server can write outside the configured folders. Use one shared single-component check for pull, download, write_game and remove_local.

Plan: docs/superpowers/plans/2026-12-22-core-review-fixes.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Download returns UnsafeName for an unsafe system or file name before creating anything on disk
- [x] #2 Duplicate name checks in library.rs and remove_local.rs are replaced by the shared one
- [x] #3 Pull skips an item whose file name or emulator contains a separator, is '..' or is absolute, counts it as failed, reports it and continues
- [x] #4 A name containing ':' is rejected on Windows and still works on Linux
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
safe_component moved to fsutil.rs, used by library, download, pull, remove_local. Linux: workspace tests (534), clippy, fmt pass. AC4 Windows half (':' rejected) is unverified until Windows CI runs (red, TASK-084.01).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: Windows CI ran colon_is_unsafe_only_on_windows: ok.
<!-- SECTION:FINAL_SUMMARY:END -->
