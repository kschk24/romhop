---
id: TASK-084.19
title: 'C: romhop setup command in Rust'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-23 01:42'
labels:
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: medium
ordinal: 184000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The last missing Python command. romhop install-desktop is dropped on purpose because the installer creates the desktop entry.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 romhop setup asks for the same things and saves the same values as the Python command
- [ ] #2 README no longer mentions install-desktop
- [ ] #3 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
From TASK-040: setup must use connect::save_connection and print the same keyring warning as login when it returns one.
<!-- SECTION:NOTES:END -->
