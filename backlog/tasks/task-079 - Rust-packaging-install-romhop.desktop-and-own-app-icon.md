---
id: TASK-079
title: 'Rust packaging: install romhop.desktop and own app icon'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 03:23'
updated_date: '2026-12-22 13:56'
labels:
  - app-icon
  - rust-cutover
dependencies:
  - TASK-084.06
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
priority: medium
ordinal: 160000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On Wayland, KWin takes a window's icon from the installed .desktop file whose name matches the window app_id. The Rust GUI already sets app_id to romhop (crates/romhop-gui/src/lib.rs), but no romhop.desktop or romhop hicolor icon is installed, so KDE shows a generic icon. gpui sets window icons on X11 only. Packaging should install the files. Reuse the layout of _linux_paths and install_linux in src/romhop/gui/launcher_install.py. Icon sources are in docs/design/.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 romhop.desktop is installed with Icon=romhop and its basename equals the app_id
- [x] #2 docs/design/icon.svg installs as hicolor scalable romhop.svg
- [x] #3 docs/design/16.png to 256.png install as hicolor romhop.png per size
- [x] #4 Uninstall removes the desktop file and icons
- [x] #5 On KDE Wayland the taskbar and title bar show the frog icon
- [x] #6 Upgrading from v0.1.4 replaces the old desktop entry and icons
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Test: all sizes installed with source bytes, removed on uninstall. 2. Add 16-128px PNGs to install.rs. 3. Gates. 4. User checks KDE Wayland (AC #5).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Part of TASK-084. The Windows icon moved to TASK-084.15.

Added 16-128px hicolor PNGs (ICONS table in romhop-core install.rs). Upgrade: v0.1.4 wrote the same four paths, overwritten in place. Open: AC #5, manual KDE Wayland check by user.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Linux install puts romhop.desktop and hicolor icons (16-256px, SVG) in place; uninstall removes them; upgrade from v0.1.4 overwrites the same paths. User confirmed the frog on KDE Wayland after the desktop dropped the previously shown placeholder.
<!-- SECTION:FINAL_SUMMARY:END -->
