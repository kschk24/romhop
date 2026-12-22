---
id: TASK-059
title: Atomic mapping_cache write (tmp + os.replace) to survive crash mid-write
status: To Do
assignee: []
created_date: '2026-06-25 18:01'
updated_date: '2026-06-25 18:02'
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
- [ ] #1 Cache writes go to a temp file then os.replace onto the real path (atomic)
- [ ] #2 Corrupt/partial cache file on load degrades gracefully (empty + warning), no traceback
- [ ] #3 Test simulates partial write / corrupt JSON and asserts recovery
<!-- AC:END -->
