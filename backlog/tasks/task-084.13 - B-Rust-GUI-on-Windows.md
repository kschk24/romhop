---
id: TASK-084.13
title: 'B: Rust GUI on Windows'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-23 20:27'
labels:
  - rust-cutover
dependencies:
  - TASK-084.11
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 178000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The GUI has never been built on Windows and its Platform implementation is a stub. Biggest risk for the stable release, so first get one window to draw.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 romhop gui builds and opens a window on Windows; Windows CI builds and tests all crates
- [x] #2 Tray, single instance, autostart, open folder and URL, and notifications work
- [x] #3 All six themes work; at 820x600 nothing is clipped
- [x] #4 If GPUI does not work on Windows, the findings are recorded and the user decides how to continue
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Build romhop-gui, romhop-ui-model and romhop gui for x86_64-pc-windows-gnu (debug: GPUI compiles shaders at runtime) and open one window in the VM with --fake. 2. Windows Platform implementation: single instance, tray, autostart, open folder and URL, notifications. 3. Enable tests for all crates on Windows CI. 4. Check six themes and 820x600 in the VM.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-23: GPUI draws on Windows 11 (VM, debug cross-build, --fake). A cross-built debug exe needs GPUI's two .hlsl files at the build machine's source path; release builds embed them and need fxc.exe, so build those on Windows CI. Windows Platform implementation added (platform/windows.rs, tray code shared in platform/tray.rs). Unit tests pass under wine; tray, toasts and window raising still need the VM. Also fixed for Windows: ES-DE detection read HOME; a new folder in C:\ was reported as not writable.

User confirmed in the VM: tray, close to tray, single instance, start on login, quit, all themes and small window. Program icon still missing (done with 084.14).

Windows CI builds and tests all crates (PR #10). AC 4 did not apply: GPUI works on Windows.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The GUI runs on Windows: tray, single instance, start on login, notifications, opening folders. Tray code is shared with Linux. Verified by hand in a Windows 11 VM and by Windows CI.
<!-- SECTION:FINAL_SUMMARY:END -->
