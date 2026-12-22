---
id: TASK-084.20
title: 'C: Check that v0.1.4 can read files written by Rust'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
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
- [ ] #1 v0.1.4 starts and lists the library with settings, caches and token written by the Rust app
- [ ] #2 README or the release notes describe how to go back
- [ ] #3 Differences are fixed or documented
<!-- AC:END -->
