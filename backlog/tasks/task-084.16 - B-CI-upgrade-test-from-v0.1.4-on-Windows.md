---
id: TASK-084.16
title: 'B: CI upgrade test from v0.1.4 on Windows'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
labels:
  - rust-cutover
dependencies:
  - TASK-084.15
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 181000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Same purpose as the Linux upgrade test.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 CI installs the real v0.1.4 setup, writes settings, caches and a token, then runs the Rust setup with v0.1.4's flags
- [ ] #2 It checks exit code, installed version, settings, caches, token and that _internal is gone
<!-- AC:END -->
