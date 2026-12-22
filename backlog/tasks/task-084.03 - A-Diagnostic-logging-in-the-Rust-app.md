---
id: TASK-084.03
title: 'A: Diagnostic logging in the Rust app'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
labels:
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 168000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rust has no logging. Port the behaviour of the Python app (TASK-030, TASK-032) so failed updates and beta bugs can be diagnosed.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 CLI and GUI write a rotating log file with the API token redacted
- [ ] #2 CLI -v shows detailed output
- [ ] #3 Settings has a detailed-logging toggle, Open log folder and Export logs
- [ ] #4 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
