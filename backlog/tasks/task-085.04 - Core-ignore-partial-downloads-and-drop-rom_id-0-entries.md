---
id: TASK-085.04
title: 'Core: ignore partial downloads and drop rom_id 0 entries'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:22'
updated_date: '2026-12-22 08:48'
labels:
  - core-review-fixes
dependencies:
  - TASK-085.03
references:
  - docs/superpowers/plans/2026-12-22-core-review-fixes.md
parent_task_id: TASK-085
priority: high
ordinal: 104
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Kept resume files (.part, .part.json) are indexed as local games and can be uploaded to RomM. Separately, a failed scan after upload seeds a cache entry with rom_id 0; entries overwrite each other, sync sends saves to rom 0, and they make real entries ambiguous.

Plan: docs/superpowers/plans/2026-12-22-core-review-fixes.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Scan, upload and the GUI never list .part or .part.json files, and downloads still resume
- [x] #2 No cache entry with rom_id 0 is written, and existing ones are dropped when the cache loads
- [x] #3 After an upload whose scan failed, the message tells the user to scan in RomM and then run romhop scan
- [x] #4 After that romhop scan, saves of the uploaded game sync
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Local index skips .part/.part.json; upload no longer writes a rom_id 0 entry and the cache drops old ones on load; message says to scan in RomM then run romhop scan. Commit 2966601; workspace tests and clippy pass.
<!-- SECTION:FINAL_SUMMARY:END -->
