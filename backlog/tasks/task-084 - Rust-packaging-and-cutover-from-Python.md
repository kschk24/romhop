---
id: TASK-084
title: Rust packaging and cutover from Python
status: In Progress
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-23 01:33'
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
- [ ] #1 All subtasks, TASK-079 and TASK-040 are done
- [ ] #2 0.2.0 is published for Linux and Windows
<!-- AC:END -->
