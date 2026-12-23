---
id: TASK-060
title: Startup reconciliation pass in sync before entering watch loop
status: To Do
assignee: []
created_date: '2026-06-25 18:01'
updated_date: '2026-12-23 01:33'
labels:
  - architecture-analysis
  - Bug
dependencies: []
priority: high
ordinal: 81000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Source: architecture review consensus (all 4 reviews). watch_and_push (sync.py:78) only reacts to live watchfiles events; events fired while the app was closed / during sleep / reboot / network drop are missed, leaving saves+states unsynced. Add a one-shot reconciliation sweep of the watched dirs at startup that pushes anything newer than last-synced before the watch loop begins.

Needs a notion of last-sync state (mtime per file or a watermark) to avoid re-pushing everything every launch. Reuse is_watched_file filtering + existing push path so behavior matches the live watcher exactly.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On startup, watch_and_push sweeps watched dirs once and pushes files changed since last sync, before entering the watch() loop
- [ ] #2 Reconciliation does not re-push unchanged files on every launch (watermark/mtime tracked)
- [ ] #3 Sweep uses the same is_watched_file filter + push path as the live watcher (no behavior drift)
- [ ] #4 Test asserts a file modified while not watching gets pushed on next startup
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
DESIGN DECISION (resolve before/early in impl): where to persist last-sync watermark.
Options: (a) per-file mtime compared against a stored map in mapping_cache, (b) single timestamp watermark in config/state file, (c) reuse RomM-side updated_at to compare remote vs local.
Recommend (b) lightweight watermark in a dedicated runtime-state file (NOT config SCHEMA — keep user settings vs session state separate, per review rhanalysis2). Sweep pushes files with mtime > watermark, then advances watermark. Confirm choice with maintainer if it grows complex.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-23: dropped. The user decided against a startup push in TASK-072.22.
<!-- SECTION:NOTES:END -->
