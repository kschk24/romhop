---
id: TASK-073
title: 'Rust GUI: custom client-side title bar for unified look'
status: In Progress
assignee: []
created_date: '2026-12-21 12:00'
updated_date: '2026-12-22 16:09'
labels:
  - rust-rewrite
  - gui
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.04
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
ordinal: 117000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Replace the OS window decorations with an app-drawn title bar so the window looks the same on KDE, Hyprland, Windows. Bar uses the app theme and holds the window controls; can host app content (e.g. connection lamp, sync indicator) later.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Window renders its own title bar in theme colors, no native decorations
- [x] #2 Minimize, maximize/restore, close buttons work
- [x] #3 Drag on bar moves window; double-click toggles maximize
- [x] #4 Window edges still resizable
- [ ] #5 Works on Linux Wayland + X11 and Windows; tiling WM (Hyprland) not broken
- [x] #6 Close, maximize and minimize sit on the olive, yellow and orange stripe ends as in docs/design/screens/shell.svg, with 24x24 hit areas, hover disc and tooltips, and stay usable while a dialog is open
- [x] #7 With server-side decorations, or for a control the compositor does not support, the glyph is hidden and the stripes stay
- [x] #8 The outer 8 px (corners 16 px) resize the window; there is no grip and no rounded corner while maximized or tiled
- [x] #9 Close hides to the tray when one exists and quits otherwise, as before
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-22: part of the GUI redesign plan (TASK-077, label gui-redesign). The title bar is the header of the stripe frame from TASK-077.04. Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §5.3, lamp and sync stay in the footer.

Built. AC1-5, AC8, AC9 need the running app (KDE Wayland, X11, Hyprland, Windows). Windows path (window_control_area) is untested and uncompiled: Linux host only.

2026-12-22: AC1-4, 8, 9 passed in the TASK-077.17 desktop check (user report). AC5 stays open: Windows untested (TASK-084.13).
<!-- SECTION:NOTES:END -->
