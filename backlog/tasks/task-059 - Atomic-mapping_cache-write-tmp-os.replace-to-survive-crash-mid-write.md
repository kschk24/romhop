---
id: TASK-059
title: Atomic mapping_cache write (tmp + os.replace) to survive crash mid-write
status: Done
assignee: []
created_date: '2026-06-25 18:01'
updated_date: '2026-12-24 01:42'
labels:
  - architecture-analysis
  - Bug
dependencies: []
priority: high
ordinal: 80000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Source: architecture review consensus (rhanalysis1/2). mapping_cache.py:72 does path.write_text(json.dumps(...)) — non-atomic. Crash/kill mid-write corrupts the cache, losing the download<->scan save-sync glue. Mirror the existing .part->finalize download pattern: write to a temp sibling then os.replace.

Optional: on load, if JSON is corrupt, fall back to empty cache + warn rather than crashing.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Cache writes go to a temp file then os.replace onto the real path (atomic)
- [x] #2 Corrupt/partial cache file on load degrades gracefully (empty + warning), no traceback
- [x] #3 Test simulates partial write / corrupt JSON and asserts recovery
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. AC1 already met: mapping_cache writes through fsutil::write_atomic (temp file, sync, rename).
2. MappingCache::load: corrupt JSON or invalid UTF-8 gives an empty cache, a log warning and a .bak copy, like settings.ini. Real I/O errors stay errors (TASK-093).
3. Tests in crates/romhop-core/tests/mapping_cache.rs.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
AC1 was already met by the Rust port (fsutil::write_atomic). I/O errors on load stay errors; TASK-093 covers those for the download queue.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
MappingCache::load treats a corrupt file as empty, logs a warning and keeps a copy in mapping_cache.json.bak. Before, it failed every command that needs the cache. Verified with new tests in crates/romhop-core/tests/mapping_cache.rs, the workspace test suite, clippy, fmt and check_core_rule.sh.
<!-- SECTION:FINAL_SUMMARY:END -->
