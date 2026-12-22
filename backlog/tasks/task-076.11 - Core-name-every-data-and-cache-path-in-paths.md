---
id: TASK-076.11
title: 'Core: name every data and cache path in paths'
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
ordinal: 195000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Cover, library list and download queue paths are built in romhop-ui-model/src/real. romhop-gui/src/covers.rs works out the thumbnail folder with its own copy of the cache folder rules. Proposed: named functions in core paths for covers, thumbs, library.json and download_queue.json.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 File and folder names of romhop data and cache files appear only in core paths
- [ ] #2 ThumbDisk no longer reads XDG_CACHE_HOME, HOME or LOCALAPPDATA itself
- [ ] #3 Existing files on Linux and Windows are found at the same locations as before
<!-- AC:END -->
