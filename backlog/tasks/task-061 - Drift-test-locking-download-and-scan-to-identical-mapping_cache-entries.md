---
id: TASK-061
title: Drift test locking download and scan to identical mapping_cache entries
status: To Do
assignee: []
created_date: '2026-06-25 18:01'
updated_date: '2026-06-25 18:02'
labels:
  - architecture-analysis
  - test
dependencies: []
priority: medium
ordinal: 82000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Source: architecture review (rhanalysis3 drift concern). CLAUDE invariant says download and scan must produce identical cache entries via shared library.candidate_basenames + mapping_cache.seed_entry. Already centralized, but nothing pins it — future edits to one path could silently diverge. Add a regression test that drives both download seeding and scan seeding for the same rom and asserts byte-identical cache entries.

Pure guard, no production code change expected.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test seeds the cache via the download path and via the scan path for the same rom + platform
- [ ] #2 Test asserts the resulting cache entries are identical (key + rom_id + system + candidates)
- [ ] #3 Test lives where it will fail loudly if either seeding path changes shape
<!-- AC:END -->
