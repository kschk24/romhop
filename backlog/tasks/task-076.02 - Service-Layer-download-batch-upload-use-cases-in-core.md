---
id: TASK-076.02
title: 'Service Layer: download batch + upload use cases in core'
status: Done
assignee: []
created_date: '2026-12-21 12:52'
updated_date: '2026-12-21 12:54'
labels:
  - rust-rewrite
  - core-dedup
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
ordinal: 122000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Move download batch (already-local skip + mapping seed + counts) and upload (platform create + session path) into romhop-core; cmd_download/cmd_upload and real/download/real/upload become thin adapters. Started 2026-12-21 on rust-rewrite (Sonnet agent).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 core download_batch with event callback; CLI + GUI both call it; GUI skips already-local games
- [x] #2 core upload use case owns platform create + upload_session.json path; CLI + GUI both call it
- [x] #3 CLI output + e2e unchanged; core tests for skip/cancel/failure/platform create; cargo test --workspace green
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21: c82cc4f, 33c693d, 6dac389 on rust-rewrite (not pushed). Core APIs: download::download_batch + BatchEvent; upload_flow (UploadPlan, find_unmatched, resolve_jobs, upload_jobs); UploadSession::beside + paths::sibling_data_file; sync_watch::watch_saves + SyncEvent::Started; config::check_roms_root. Sync orchestration also moved. GUI DownloadSummary/BatchFinished gained skipped. 357 tests pass, clippy clean, CLI output + e2e unchanged. grep: no download_rom/run_upload_batch/create_platform/watch_and_push/index_local_library calls left in romhop-cli or ui-model. Edge: final cache.save() failure returns Err -> GUI summary shows 0 though files downloaded (activity error emitted).
<!-- SECTION:NOTES:END -->
