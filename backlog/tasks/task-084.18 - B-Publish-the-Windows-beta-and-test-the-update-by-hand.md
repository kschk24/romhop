---
id: TASK-084.18
title: 'B: Publish the Windows beta and test the update by hand'
status: Done
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-23 21:33'
labels:
  - rust-cutover
dependencies:
  - TASK-084.16
  - TASK-084.17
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
- [ ] #1 The user published a beta with both installers
- [ ] #2 v0.1.4 on Windows updated to it by clicking Update; the app reopened with settings and token intact
- [ ] #3 A second beta was installed through the Rust updater on Windows
<!-- AC:END -->
