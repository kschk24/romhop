---
id: TASK-084.21
title: 'C: Stable release 0.2.0 and removal of the Python code'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
labels:
  - rust-cutover
dependencies:
  - TASK-084.18
  - TASK-084.19
  - TASK-040
  - TASK-084.20
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 186000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Claude prepares and checks the gate in spec section 7. The user bumps the version and pushes the tag.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every item of the gate in spec section 7 is met, including feedback from at least one outside tester
- [ ] #2 Python source, tests, PyInstaller files, Python CI and pyproject.toml are removed; README and CLAUDE.md describe the Rust project
- [ ] #3 The user published 0.2.0; v0.1.4 with default settings is offered it on both systems
<!-- AC:END -->
