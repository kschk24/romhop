---
id: TASK-071.06
title: 'Rust upload: checkbox picker instead of single upload-all confirm'
status: Done
assignee: []
created_date: '2026-12-20 21:03'
updated_date: '2026-12-21 02:02'
labels:
  - rust-rewrite
  - rust-phase2-followups
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-071
priority: medium
ordinal: 98000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rust upload asks one 'upload all?' confirm. Python (src/romhop/cli.py) shows an InquirerPy checkbox picker on a tty so the user selects which games to upload. Port the picker; keep non-tty fallback.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 TTY: checkbox picker lists candidates, only selected ones upload
- [x] #2 Non-TTY behavior matches Python
- [x] #3 Empty selection uploads nothing and exits cleanly
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
1165b10: inquire MultiSelect, nothing pre-checked, Prompts seam for tests. Deviations: no group headers (labels system/game); Esc/Ctrl-C = empty selection exit 0; no ctrl+a (inquire uses arrows).
<!-- SECTION:NOTES:END -->
