---
id: TASK-084.18
title: 'B: Publish the Windows beta and test the update by hand'
status: Done
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-25 21:05'
labels:
  - rust-cutover
dependencies:
  - TASK-084.16
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 218000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Claude prepares. The user publishes and tests, using the VM from docs/superpowers/handoffs/2026-11-30-win11-vm-virt-manager.md.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The user published a beta with both installers
- [x] #2 v0.1.4 on Windows updated to it by clicking Update; the app reopened with settings and token intact
- [x] #3 A second beta was installed through the Rust updater on Windows
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-25: v0.2.0-beta.4 to beta.6 are published with both installers, and beta.6 was installed through the Rust updater on the Windows VM. Criterion 2 has no recorded check yet.

2026-12-25: v0.1.4 on the Windows VM updated to v0.2.0-beta.6 by clicking Update; the RomM connection was kept.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The Windows betas are published. Updating from v0.1.4 and from beta to beta worked by hand on Windows.
<!-- SECTION:FINAL_SUMMARY:END -->
