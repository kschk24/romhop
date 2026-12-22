---
id: TASK-076.07
title: 'Core: typed ROMs folder problems'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:29'
updated_date: '2026-12-22 09:53'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-076.06
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
priority: medium
ordinal: 191000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
config::roms_root_problem returns a CLI sentence. vm/wizard.rs folder_problem_text cuts it apart to reword it for the GUI. Proposed: RomsRootIssue variants (not set, missing path, not a directory, not writable) carrying the paths; each frontend words them.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 roms_root problems are returned as typed variants
- [x] #2 The wizard no longer splits or replaces parts of a core message
- [x] #3 CLI output is unchanged
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
roms_root_problem returns RomsRootIssue {NotSet, Missing, NotADirectory, NotWritable}; wizard words variants in vm/failure.rs instead of cutting the CLI sentence; Error::RomsRoot carries it. CLI text unchanged. Tests and clippy pass.
<!-- SECTION:FINAL_SUMMARY:END -->
