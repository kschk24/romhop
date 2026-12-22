---
id: TASK-076.08
title: 'Core: scan checks that the ROMs folder is usable'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:29'
updated_date: '2026-12-22 10:49'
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
- [x] #1 romhop scan with an unusable ROMs folder reports the problem and exits 1
- [x] #2 The check runs in core before any network request, for preview_scan and run_scan
- [x] #3 The separate checks in cmd_scan and real/misc.rs are gone
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. check_roms_root in core scan::preview_scan. 2. CLI words Error::RomsRoot in report_error; split scan_with_client for tests. 3. GUI words it in vm::failure::describe; drop check in real/misc.rs. 4. Tests core + CLI + GUI.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
preview_scan checks the ROMs folder before any request; CLI words Error::RomsRoot in report_error, GUI in vm::failure. Logged-out + no ROMs folder now reports 'Not logged in' first. Workspace tests and clippy pass.
<!-- SECTION:FINAL_SUMMARY:END -->
