---
id: TASK-076.08
title: 'Core: scan checks that the ROMs folder is usable'
status: To Do
assignee: []
created_date: '2026-12-22 08:29'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-076.07
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
priority: medium
ordinal: 192000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
real/misc.rs checks before a scan that roms_root is set and usable. cmd_scan only checks that it is set, so the CLI can scan an unusable folder and report no local games. Proposed: do the check inside core preview_scan, so run_scan gets it too.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 romhop scan with an unusable ROMs folder reports the problem and exits 1
- [ ] #2 The check runs in core before any network request, for preview_scan and run_scan
- [ ] #3 The separate checks in cmd_scan and real/misc.rs are gone
<!-- AC:END -->
