---
id: TASK-084.14
title: 'B: romhop.com as the Windows command line program'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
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
- [ ] #1 Starting romhop.exe from a shortcut opens the GUI without a console window
- [ ] #2 romhop <command> in cmd and PowerShell waits, returns the right exit code, supports pipes and shows interactive prompts
- [ ] #3 romhop without arguments in a terminal opens the GUI
<!-- AC:END -->
