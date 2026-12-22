---
id: TASK-076.11
title: 'Core: name every data and cache path in paths'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:29'
updated_date: '2026-12-22 10:56'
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
- [x] #1 File and folder names of romhop data and cache files appear only in core paths
- [x] #2 ThumbDisk no longer reads XDG_CACHE_HOME, HOME or LOCALAPPDATA itself
- [x] #3 Existing files on Linux and Windows are found at the same locations as before
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. core paths: covers_dir, thumbs_dir, library_cache_path, download_queue_path, upload_session_path, legacy_settings_path; sibling_data_file private. 2. Use them; ThumbDisk default_location goes, ui-model re-exports thumbs_dir. 3. Tests pin locations per OS.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
core paths names covers, thumbs, library.json, download_queue.json, upload_session.json, legacy settings.json. Windows thumbs keep %LOCALAPPDATA%\romhop\thumbs. Only edge difference: a relative XDG_CACHE_HOME is now honoured for thumbs, as it already was for covers. Tests + clippy pass.
<!-- SECTION:FINAL_SUMMARY:END -->
