---
id: TASK-072.22
title: 'Sync first run: startup reconcile pushes every save when no sync_seen state'
status: Done
assignee: []
created_date: '2026-12-21 13:16'
updated_date: '2026-12-21 13:27'
labels:
  - rust-rewrite
  - rust-gui
  - core-dedup
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
ordinal: 129000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Smoke 2026-12-21: enabling sync in a fresh data dir pushed saves although no game was running. Cause: Rust watch_and_push reconciles at start (sync_watch.rs ~81): every watched file whose digest differs from persisted sync_seen.json is pushed. No sync_seen.json -> everything pushed once. Python had no startup reconcile (in-memory seen, only live changes). Intended catch-up for changes made while the app was closed, but first-run behaviour is undecided.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Check what RomM does on re-upload of an existing save (overwrite vs duplicate entry); record in notes
- [x] #2 User decides first-run behaviour: (a) push all, (b) baseline digests without pushing, (c) compare with server save timestamps/hash and push only newer
- [x] #3 Implemented in core sync_watch (shared by CLI romhop sync and GUI); CLI + GUI behave the same; tests cover first run with/without state
- [x] #4 No startup push: enabling sync uploads nothing until a watched save/state file changes (CLI romhop sync and GUI)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21 USER DECISION: no startup reconcile, Python parity. Sync pushes only files that change while watching; 'sync active' status then means exactly that. Remove the reconcile walk from core watch_and_push (CLI + GUI both). Persisted sync_seen digests may stay only to skip no-op writes of live events. Duplicate-on-reupload check (AC#1) no longer blocking, still worth recording.

2026-12-21: c909957. Startup reconcile + persisted sync_seen.json removed; in-memory seen only (Python parity). Tests: no startup push, changed file pushed once, same content skipped. 364 pass.
<!-- SECTION:NOTES:END -->
