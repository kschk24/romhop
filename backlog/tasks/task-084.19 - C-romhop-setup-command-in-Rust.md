---
id: TASK-084.19
title: 'C: romhop setup command in Rust'
status: Done
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-25 19:55'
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
- [x] #1 romhop setup asks for the same things and saves the same values as the Python command
- [x] #2 README no longer mentions install-desktop
- [x] #3 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Shared prompt helpers that take a reader, so tests feed answers. 2. cmd_setup: same questions, order and saved values as v0.1.4; hidden token input on a terminal. 3. Save through connect::save_connection; login and setup share the keyring warning. 4. Offer the scan at the end. 5. README, CHANGELOG.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
From TASK-040: setup must use connect::save_connection and print the same keyring warning as login when it returns one.

2026-12-23: romhop setup added (cmd_setup.rs), saves through connect::save_connection and shares the keyring warning with login. 884 workspace tests, clippy, fmt and core rule pass. Real binary checked in a terminal without a keyring: token hidden, settings saved, warning shown, exit 1. Not yet merged.

Merged with #12, released in v0.2.0-beta.5.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
romhop setup asks the same questions as v0.1.4 and saves through the shared connection code. Verified with tests and by hand in a terminal.
<!-- SECTION:FINAL_SUMMARY:END -->
