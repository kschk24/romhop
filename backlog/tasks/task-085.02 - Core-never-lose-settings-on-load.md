---
id: TASK-085.02
title: 'Core: never lose settings on load'
status: To Do
assignee: []
created_date: '2026-12-22 08:22'
updated_date: '2026-12-22 08:23'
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
- [ ] #1 On Windows a settings.ini in the ANSI code page loads with non-ASCII paths intact
- [ ] #2 A settings.ini that cannot be decoded or parsed is copied to settings.ini.bak before defaults are returned
- [ ] #3 roms_root, saves_dir and states_dir starting with ~ are expanded on load, from settings.ini and legacy settings.json
<!-- AC:END -->
