---
id: TASK-076.10
title: 'Core: move queue duplicate check and queue lookup out of the GUI adapter'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:29'
updated_date: '2026-12-22 10:54'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-076.08
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
priority: medium
ordinal: 194000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
real/download.rs filters games that are already queued before calling push_roms, and decides where queued games are looked up (games queued this session, cached library plus ping, full server list). Proposed: push_roms skips duplicates; core resolve_queue owns the lookup order.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 DownloadQueue::push_roms never queues the same game twice
- [x] #2 The lookup order lives in core with tests for each source and for an unreachable server keeping the queue
- [x] #3 GUI queue behaviour is unchanged
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. push_roms skips queued ids; DownloadQueue::rom_ids. 2. core download_queue::resolve_queue (session, cache+ping, server list), connects only past step 1. 3. Adapter passes known map and connect. 4. Tests per source + unreachable keeps queue.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
DownloadQueue::push_roms dedupes; core download_queue::resolve_queue owns the lookup order with tests per source and unreachable server. Tests + clippy pass.
<!-- SECTION:FINAL_SUMMARY:END -->
