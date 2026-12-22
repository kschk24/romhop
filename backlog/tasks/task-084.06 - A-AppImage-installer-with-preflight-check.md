---
id: TASK-084.06
title: 'A: AppImage installer with preflight check'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 13:41'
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
- [x] #1 --appimage-bootstrap checks for a usable graphics adapter first; on failure it reports the reason, exits non-zero and leaves the old install working
- [x] #2 Installs by copying to a temporary folder and swapping; refreshes ~/.local/bin/romhop
- [x] #3 A first install starts the app; an upgrade exits 0 without starting it
- [x] #4 The build script produces one romhop-installer-<version>-x86_64.AppImage from a stripped release binary and includes OFL.txt
- [x] #5 The AppImage starts on Ubuntu 22.04
- [x] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
From TASK-084.03: uninstall must also remove romhop_core::paths::log_dir() (Linux: ~/.local/state/romhop/log).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
romhop_core::install::install() copies the AppImage program folder beside ~/.local/lib/romhop, swaps by rename, rewrites command link, menu entries and icons. --appimage-bootstrap runs the GUI smoke start as preflight, then installs; only a first install starts the app. build_appimage.sh builds with cargo (stripped, OFL.txt inside). Verified in rootless Ubuntu 22.04 (Xvfb, lavapipe, APPIMAGE_EXTRACT_AND_RUN, no FUSE): no display and no graphics adapter exit 1 and keep the old install; first install starts the app; upgrade over a v0.1.4 layout with LD_LIBRARY_PATH exits 0 without starting. cargo test --workspace and clippy clean. package.yml still runs PyInstaller before the script; TASK-084.08 replaces it, so tag nothing before that.
<!-- SECTION:FINAL_SUMMARY:END -->
