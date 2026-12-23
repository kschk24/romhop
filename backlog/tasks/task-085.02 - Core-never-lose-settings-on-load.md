---
id: TASK-085.02
title: 'Core: never lose settings on load'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:22'
updated_date: '2026-12-23 01:33'
labels:
  - core-review-fixes
dependencies:
  - TASK-085.01
references:
  - docs/superpowers/plans/2026-12-22-core-review-fixes.md
parent_task_id: TASK-085
priority: high
ordinal: 102
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
load_settings silently returns defaults for a settings.ini that is not UTF-8, which the Python app writes on Windows for non-ASCII paths; the next save then overwrites the real settings. It also leaves a leading ~ in paths unexpanded, so downloads land in a literal ~ folder.

Plan: docs/superpowers/plans/2026-12-22-core-review-fixes.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 On Windows a settings.ini in the ANSI code page loads with non-ASCII paths intact
- [x] #2 A settings.ini that cannot be decoded or parsed is copied to settings.ini.bak before defaults are returned
- [x] #3 roms_root, saves_dir and states_dir starting with ~ are expanded on load, from settings.ini and legacy settings.json
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
config.rs: ANSI decode via windows-sys on Windows, settings.ini.bak before defaults (copy is best effort), ~ expanded in apply_raw. Linux: workspace tests (537), clippy, fmt pass; Windows fn type-checked for x86_64-pc-windows-gnu. AC1 unverified until Windows CI runs (red, TASK-084.01).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: Windows CI ran ansi_ini_keeps_non_ascii_paths: ok.
<!-- SECTION:FINAL_SUMMARY:END -->
