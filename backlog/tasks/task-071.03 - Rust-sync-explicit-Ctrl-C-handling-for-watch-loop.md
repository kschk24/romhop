---
id: TASK-071.03
title: 'Rust sync: explicit Ctrl-C handling for watch loop'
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
ordinal: 95000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
romhop sync (Rust) relies on default SIGINT, so Ctrl-C kills the process mid-upload with no clean shutdown. Install a handler that sets the stop flag so the watch loop exits cleanly, like Python's stop_event path.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Ctrl-C sets stop signal; watch loop exits after current upload
- [x] #2 Exit code and message match Python sync behavior
- [x] #3 No partial mapping_cache write on interrupt
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
7b57a88: ctrlc handler installed once, forwards to swappable CancelToken; watch_saves_with seam. Aborted! + exit 1 like click. Real SIGINT not tested.
<!-- SECTION:NOTES:END -->
