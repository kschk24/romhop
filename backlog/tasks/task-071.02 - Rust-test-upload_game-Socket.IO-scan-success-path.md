---
id: TASK-071.02
title: 'Rust test: upload_game Socket.IO scan-success path'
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
priority: low
ordinal: 94000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Socket.IO scan-success path is not tested at upload_game level: no websocket fake exists there. Add a fake (or injectable seam) so upload_game's post-upload scan success is covered end to end.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Websocket/Socket.IO fake or seam usable from upload_game tests
- [x] #2 Test covers upload then scan success outcome
- [x] #3 No network needed
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
766b4da: tiny_http fake serves REST + websocket Socket.IO scan:done; test scan_success_seeds_cache_with_real_rom_id_and_no_fallback. No prod change.
<!-- SECTION:NOTES:END -->
