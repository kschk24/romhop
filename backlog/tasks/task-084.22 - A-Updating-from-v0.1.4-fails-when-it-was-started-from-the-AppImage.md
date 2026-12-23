---
id: TASK-084.22
title: 'A: Updating from v0.1.4 fails when it was started from the AppImage'
status: Done
assignee: []
created_date: '2026-12-22 20:29'
updated_date: '2026-12-23 01:33'
labels:
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 197000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
v0.1.4 started from its .appimage file passes its bundled libraries to the new installer in LD_LIBRARY_PATH. AppRun's /bin/sh loads the old libreadline and exits 127 (symbol lookup error: rl_print_keybinding), seen on Arch with 0.2.0-beta.1. Must ship in beta.2, before stable.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 AppRun starts the installer without the caller's LD_LIBRARY_PATH
- [x] #2 A CI test fails if AppRun passes the library path on
- [x] #3 The user updated a v0.1.4 that was started from the AppImage to beta.2 by clicking Update
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Checked on Arch with v0.1.4's libraries on the path: beta.1 AppImage exits 127, the branch build starts and reaches its display check.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent.
<!-- SECTION:FINAL_SUMMARY:END -->
