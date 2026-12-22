---
id: TASK-084.12
title: 'B: Read the Windows token that Python stored'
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
ordinal: 177000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Python stores the token under the Credential Manager target name romhop. Rust looks for api_token.romhop, so every Windows user would have to log in again. See crates/romhop-core/src/token.rs.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Rust reads and writes the target name romhop on Windows; Linux is unchanged
- [ ] #2 Windows CI writes a token with Python keyring and reads the same value in Rust, and the other way round
- [ ] #3 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
