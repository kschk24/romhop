---
id: TASK-084.21
title: 'C: Stable release 0.2.0 and removal of the Python code'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-25 21:05'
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
- [x] #1 Python source, tests, PyInstaller files, Python CI and pyproject.toml are removed; README and CLAUDE.md describe the Rust project
- [ ] #2 The user published 0.2.0; v0.1.4 with default settings is offered it on both systems
- [x] #3 Every item of the gate in spec section 7 is met
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-23: AC #2 done ahead of the gate on user request (branch chore/remove-python), overriding spec decision 'Python stays as reference until stable'. Last tree with the Python code: c20aead. Windows tasks can read it with git show c20aead:src/romhop/... . Windows .ico for TASK-084.15: docs/design/icon.ico. packaging/windows/romhop.iss kept, still points at PyInstaller output.

2026-12-24: the user dropped the outside testers, so stable no longer waits for their feedback. TASK-084.17 archived.

2026-12-25: every gate item of spec section 7 is met: upgrade tests in CI and by hand on both systems, beta-to-beta updates on both, setup and keyring warning done, no open high-priority bug.
<!-- SECTION:NOTES:END -->
