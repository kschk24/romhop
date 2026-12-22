---
id: TASK-084.04
title: 'A: Updater in romhop-core (GitHub Releases, Linux apply)'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
labels:
  - rust-cutover
dependencies:
  - TASK-084.03
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 169000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Replace the RealUpdate stub in crates/romhop-ui-model/src/real/misc.rs. The whole use case lives in romhop-core; RealUpdate only maps events. Reference: src/romhop/update.py. Windows apply is part of the Windows installer task.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Finds newer stable releases, and prereleases only when update_include_prereleases is on; beta versions sort correctly
- [ ] #2 Does nothing in development builds or when the install folder is not writable
- [ ] #3 Streams the installer to disk and refuses it when SHA256SUMS or its entry is missing or does not match; verifies again right before running it
- [ ] #4 Restart now installs and reopens the app; Later installs on the next full quit; closing to the tray does not install
- [ ] #5 The download queue's update barrier installs and restarts, and queued downloads resume afterwards
- [ ] #6 Failures are logged and shown in the banner with Try again; tests use fakes and no network
- [ ] #7 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
