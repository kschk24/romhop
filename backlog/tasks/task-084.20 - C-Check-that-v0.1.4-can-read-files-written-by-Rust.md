---
id: TASK-084.20
title: 'C: Check that v0.1.4 can read files written by Rust'
status: Done
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-25 19:55'
labels:
  - rust-cutover
dependencies:
  - TASK-084.11
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: medium
ordinal: 185000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The way back from a bad release is a manual reinstall of v0.1.4, so it must start with Rust-written files.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 v0.1.4 starts and lists the library with settings, caches and token written by the Rust app
- [x] #2 README or the release notes describe how to go back
- [x] #3 Differences are fixed or documented
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Released v0.1.4 AppImage in an isolated home with its own keyring and a fake RomM server. 2. Files written by the Rust binary, v0.1.4 installed over it, then CLI and GUI. 3. Edge cases: percent sign, autostart, KDE, Windows encoding. 4. Document the way back in the README.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-24: checked on Linux with the released AppImage. v0.1.4 reads settings, token (Secret Service, also with KDE set), mapping cache and platform names; scan, download and pull work, and the GUI requests the library and its covers. Caches unchanged afterwards, and the Rust app reads the settings v0.1.4 saved.
Differences, documented in the README: settings unknown to v0.1.4 are dropped when it saves; an unknown theme becomes its default; the autostart entry fails (no --tray option); a percent sign in a path crashes it; on Windows it reads the UTF-8 settings.ini as cp1252, so some letters crash it and others give wrong folders (checked with the released setup under wine).
Not checked: downgrade on real Windows, and the setup run over the Rust version there. The token on Windows is covered by the CI step 'Token shared with v0.1.4'.
README change is on branch docs/downgrade-to-v0.1.4. Not yet merged.

Merged with #14.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
v0.1.4 reads the files written by the Rust app on Linux. The README describes the way back and the known differences. A downgrade on real Windows was not checked.
<!-- SECTION:FINAL_SUMMARY:END -->
