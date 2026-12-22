---
id: TASK-083
title: 'Rust GUI: Download while a download runs is dropped'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 06:52'
labels: []
dependencies: []
ordinal: 164000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
DownloadBar::start ignored requests while the queue ran, so the detail panel Download button did nothing.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A download requested while another runs is queued and downloaded
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Enqueue while running; rerun once if the ending run missed it; keep the cancel token until the whole run ends.
<!-- SECTION:PLAN:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Fixed in screens/download.rs, two tests in tests/download_queue.rs. Workspace clippy, fmt and gui/ui-model tests pass.
<!-- SECTION:FINAL_SUMMARY:END -->
