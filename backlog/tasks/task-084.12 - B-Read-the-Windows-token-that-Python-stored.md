---
id: TASK-084.12
title: 'B: Read the Windows token that Python stored'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-23 20:27'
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
- [x] #1 Rust reads and writes the target name romhop on Windows; Linux is unchanged
- [x] #2 Windows CI writes a token with Python keyring and reads the same value in Rust, and the other way round
- [x] #3 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Windows CI roundtrip: ignored tests in romhop-core/tests/token.rs plus Python keyring steps in rust.yml. 2. token.rs: on Windows build the entry with target name romhop and set the user name after writing. 3. CHANGELOG.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Windows entry uses target name romhop. The user name must be set after writing, else Python keyring finds nothing. Roundtrip passed under wine against a C stand-in for Python keyring. AC2 is open until the Windows CI job has run.

Status 2026-12-23: committed on fix/windows-token-target, not pushed. Next: push the branch (also publishes the unpushed main commits under it), check the Windows job step 'Token shared with v0.1.4', then check AC2, set Done and merge.

Windows CI step 'Token shared with v0.1.4' passed in both directions (PR #10).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Windows stores the token under the target name romhop with user api_token, as v0.1.4 does, so upgraded users stay logged in. Verified on Windows CI against Python keyring in both directions.
<!-- SECTION:FINAL_SUMMARY:END -->
