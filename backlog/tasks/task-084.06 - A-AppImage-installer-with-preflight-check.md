---
id: TASK-084.06
title: 'A: AppImage installer with preflight check'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 13:11'
labels:
  - rust-cutover
dependencies:
  - TASK-084.05
  - TASK-084.03
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 171000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The AppImage installs into ~/.local/lib/romhop when run, as today. It must work when v0.1.4 runs it as an update. Reference: src/romhop/install_bootstrap.py and packaging/linux/.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 --appimage-bootstrap checks for a usable graphics adapter first; on failure it reports the reason, exits non-zero and leaves the old install working
- [ ] #2 Installs by copying to a temporary folder and swapping; refreshes ~/.local/bin/romhop
- [ ] #3 A first install starts the app; an upgrade exits 0 without starting it
- [ ] #4 The build script produces one romhop-installer-<version>-x86_64.AppImage from a stripped release binary and includes OFL.txt
- [ ] #5 The AppImage starts on Ubuntu 22.04
- [ ] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
From TASK-084.03: uninstall must also remove romhop_core::paths::log_dir() (Linux: ~/.local/state/romhop/log).
<!-- SECTION:NOTES:END -->
