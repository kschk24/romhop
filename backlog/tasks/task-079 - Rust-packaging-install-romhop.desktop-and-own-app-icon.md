---
id: TASK-079
title: 'Rust packaging: install romhop.desktop and own app icon'
status: To Do
assignee: []
created_date: '2026-12-22 03:23'
updated_date: '2026-12-22 08:02'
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
- [ ] #1 romhop.desktop is installed with Icon=romhop and its basename equals the app_id
- [ ] #2 docs/design/icon.svg installs as hicolor scalable romhop.svg
- [ ] #3 docs/design/16.png to 256.png install as hicolor romhop.png per size
- [ ] #4 Uninstall removes the desktop file and icons
- [ ] #5 On KDE Wayland the taskbar and title bar show the frog icon
- [ ] #6 Upgrading from v0.1.4 replaces the old desktop entry and icons
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Part of TASK-084. The Windows icon moved to TASK-084.15.
<!-- SECTION:NOTES:END -->
