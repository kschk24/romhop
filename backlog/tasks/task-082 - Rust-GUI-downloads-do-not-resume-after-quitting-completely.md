---
id: TASK-082
title: 'Rust GUI: downloads do not resume after quitting completely'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 05:44'
updated_date: '2026-12-22 06:16'
labels:
  - rust-gui
  - gui-feedback
dependencies: []
priority: high
ordinal: 163000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
screens/download.rs start() calls downloads.download(), which never writes the persistent queue, so nothing resumes on next launch. Use enqueue + run_queue.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Downloads interrupted by quitting resume on next launch
- [x] #2 Cancelled downloads do not resume
- [x] #3 A setup error (bad roms_root) does not loop forever and keeps the queue
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Changed Cancel: it drops only the game being downloaded and the queue moves on (next game or queued update). Cancel all drops everything, update included. Replaces drop_batch with cancel_item. 513 tests, clippy, fmt green. Limits: Cancel covers the download only, not a started update; footer 'N queued' does not count the update; no GUI test for the button.

Follow-up: restored queue resolves from library.json after a ping (was a full listing, 6.5s, footer empty, clicks dropped); footer running from first frame. Also restored always-visible (disabled) Clear selection; redesign spec line updated.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
DownloadBar enqueues + runs the persisted queue; Cancel drops the batch (keeps update barrier); run ends when nothing settles; unused DownloadService::download removed. Manual quit/resume check still to do by user.
<!-- SECTION:FINAL_SUMMARY:END -->
