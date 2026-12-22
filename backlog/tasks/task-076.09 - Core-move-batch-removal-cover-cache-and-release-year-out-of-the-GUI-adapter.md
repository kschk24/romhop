---
id: TASK-076.09
title: 'Core: move batch removal, cover cache and release year out of the GUI adapter'
status: To Do
assignee: []
created_date: '2026-12-22 08:29'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-076.08
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
priority: medium
ordinal: 193000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
real/library.rs holds use-case logic: the removal loop with its counts and error collection, the cover disk cache (read, refetch empty files, write) and parsing the release year. Proposed: core remove_games, cover_bytes and year_of; the adapter only maps results.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 real/library.rs has no removal loop, cover file access or date parsing
- [ ] #2 GUI behaviour is unchanged
- [ ] #3 Core tests cover partly failed removal, an empty cached cover file and the year formats tested today
<!-- AC:END -->
