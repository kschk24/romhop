---
id: TASK-084.14
title: 'B: romhop.com as the Windows command line program'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-23 20:27'
labels:
  - rust-cutover
dependencies:
  - TASK-084.13
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: medium
ordinal: 179000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
One Windows program cannot be both a clean GUI app and a proper terminal command. romhop.exe is the GUI, romhop.com the CLI; cmd and PowerShell prefer .com.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Starting romhop.exe from a shortcut opens the GUI without a console window
- [x] #2 romhop <command> in cmd and PowerShell waits, returns the right exit code, supports pipes and shows interactive prompts
- [x] #3 romhop without arguments in a terminal opens the GUI
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Second binary romhop-console (shipped as romhop.com): CLI only; gui and no arguments start romhop.exe next to it. 2. romhop.exe uses the windows subsystem. 3. Icon and version info in both. 4. Test in cmd and PowerShell in the VM.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Second binary romhop-console, installed as romhop.com. Icon and version info via winresource. VM test in cmd and PowerShell is open.

User confirmed the CLI in cmd and PowerShell in the VM. Open: the taskbar does not show the program icon (Start menu does).

Program icon correct after a clean start. Help: 'romhop help' shows the frog, narrow terminals drop it, Windows uses the real width.

All VM checks pass. Not committed yet.

Committed in PR #10.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
romhop.exe is the GUI without a console, romhop.com the command line; both carry icon and version info. Verified by hand in cmd and PowerShell.
<!-- SECTION:FINAL_SUMMARY:END -->
