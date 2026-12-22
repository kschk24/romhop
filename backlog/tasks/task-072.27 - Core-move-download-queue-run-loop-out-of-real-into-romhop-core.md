---
id: TASK-072.27
title: 'Core: move download-queue run loop out of real/ into romhop-core'
status: Done
assignee: []
created_date: '2026-12-22 01:03'
updated_date: '2026-12-22 01:05'
labels:
  - rust-gui-p3
dependencies: []
references:
  - docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
parent_task_id: TASK-072
ordinal: 134000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Reviewer finding: run_queue (segment up to update barrier, pop on settle, drop ids missing on server, restored count) lives in romhop-ui-model/src/real/download.rs, against 'core owns operations'. Move into romhop-core as download_queue::run with an event callback; real/ only maps events. Replace the QUEUES static (path, Arc ptr) with an explicit flag set when the queue loads non-empty. Spec: docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 download_queue::run in romhop-core owns barrier split, pop on settle, missing-id drop, restored count
- [x] #2 real/download.rs only maps core events to QueueEvent; no queue algorithm left there
- [x] #3 QUEUES static removed; a second RealDownloads in one process still reports Restored
- [x] #4 Existing queue tests pass; core-level tests cover barrier + restored
- [x] #5 CHANGELOG Unreleased updated; fmt, clippy -D warnings, tests green
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
run + with_queue + QueueRunEvent in core download_queue; real/download.rs maps events; restored flag set at construction when queue file non-empty (AtomicBool, swapped on first run). Fixed latent double-count of missing ids not at queue front (remove_rom).
<!-- SECTION:NOTES:END -->
