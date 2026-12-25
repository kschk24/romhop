---
id: TASK-084
title: Rust packaging and cutover from Python
status: Done
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-25 21:49'
labels:
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
priority: high
ordinal: 165000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Move users from Python v0.1.4 to the Rust app through the updater they already have, with settings, token and caches intact. Phase A: Linux beta. Phase B: Windows beta. Phase C: stable 0.2.0 on both systems.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 All subtasks, TASK-079 and TASK-040 are done
- [x] #2 0.2.0 is published for Linux and Windows
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
romhop v0.2.0, the Rust app, is published for Linux and Windows. v0.1.4 updates to it with its own updater and keeps settings and login, checked in CI and by hand on both systems.
<!-- SECTION:FINAL_SUMMARY:END -->
