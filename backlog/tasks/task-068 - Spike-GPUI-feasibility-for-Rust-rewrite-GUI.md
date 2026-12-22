---
id: TASK-068
title: 'Spike: GPUI feasibility for Rust rewrite GUI'
status: Done
assignee: []
created_date: '2026-11-29 20:00'
updated_date: '2026-12-21 14:03'
labels:
  - rust-rewrite
  - spike
dependencies: []
ordinal: 89000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Throwaway prototype answering whether GPUI fits a Rust rewrite of romhop (motivation: learning, memory, maintainability, leaving PySide6). Code lives on branch spike/gpui under spikes/gpui-spike/ and is never merged to main. Uses gpui-pre 0.3.14 (the GPUI snapshot that gpui-component targets), tray-icon 0.27 on a GTK thread, ureq, keyring v3 (same service/user as the Python app). Record the verdict and measured numbers in the final summary; that decides whether the rewrite design spec targets GPUI or falls back to Slint/iced.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Virtualized cover grid scrolls smoothly with 10k+ tiles (x10/x100 stress button)
- [x] #2 Covers load lazily from the real RomM server using the Python app's settings.ini and keyring token
- [ ] #3 Idle and loaded RSS measured and compared with the PySide6 GUI
- [x] #4 Custom retro-styled button works with hover/press states, no widget library
- [x] #5 Tray icon shows on KDE Wayland; Show reopens window, Quit exits, closing window keeps app alive
- [x] #6 Verdict (GPUI go/no-go plus pain points) recorded in the final summary
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Spike committed on branch spike/gpui @5cb65f5 (spikes/gpui-spike/, worktree .claude/worktrees/spike-gpui). Run: cargo run --release in that folder.

Verdict: GO for GPUI (pending RSS numbers + x100 stress check, AC 1 and 3).

Works: virtualized grid (uniform_list of rows), lazy covers from real RomM, reads Python settings.ini + keyring (service romhop/api_token) unchanged, custom retro button without widget lib, tray via tray-icon 0.27 on a GTK thread with close-to-tray + Show reopening a window on the persistent Entity held in a Global.

Pain points / gotchas for the real port:
- Ecosystem split: gpui 0.2.2 (crates.io) no longer builds (old xattr vs current libc); use gpui-pre (snapshot of zed, what gpui-component targets) + gpui-pre-platform (features wayland,x11). App start is gpui_platform::application().
- Docs thin; answers came from reading gpui-pre source in ~/.cargo/registry.
- QuitMode::Default quits on last window close on Linux/Windows; need cx.set_quit_mode(QuitMode::Explicit) for tray.
- img() keeps full-res decoded image: 210 IGDB 1080p covers = ~1.1 GB RSS. Decode + downscale off-thread to a RenderImage (BGRA) at 2x tile size.
- ureq 3 default 10 MiB body cap broke /api/roms at 500/page; use 100/page + higher cap.
- Baseline RSS ~389 MB with empty grid on hybrid RTX 4070 + Radeon box (Vulkan driver init); compare via PSS and on iGPU (VK_DRIVER_FILES) before drawing conclusions.
- Release binary 43 MB unstripped.
- Rust 2024 impl Trait captures all lifetimes; element-building helpers need + use<>.

Side find: TASK-069 (Python app loads url_cover instead of RomM-hosted path_cover_small).
<!-- SECTION:NOTES:END -->
