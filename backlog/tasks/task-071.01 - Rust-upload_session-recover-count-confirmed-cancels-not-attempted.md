---
id: TASK-071.01
title: 'Rust upload_session::recover: count confirmed cancels, not attempted'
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
ordinal: 93000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
crates/romhop-core/src/upload_session.rs recover() counts every cancel it attempts, because RommClient cancel_upload swallows errors. RecoveryInfo then over-reports. Make cancel_upload return its result and count only successful cancels. Failed cancels should not abort recovery.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 cancel_upload surfaces failure to the caller
- [x] #2 recover counts only cancels the server confirmed
- [x] #3 A failed cancel does not stop recovery of remaining uploads
- [x] #4 Test with MockTransport-style fake: one cancel ok, one fails, count == 1
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
477547b: cancel_upload returns Result; recover counts Ok only. Test recover_counts_only_confirmed_cancels.
<!-- SECTION:NOTES:END -->
