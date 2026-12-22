---
id: TASK-084.08
title: 'A: Release workflow builds the Rust app'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 13:51'
labels:
  - rust-cutover
dependencies:
  - TASK-084.06
  - TASK-079
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 173000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Switch .github/workflows/package.yml from PyInstaller to Rust. Linux only until the Windows installer exists.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A v* tag builds on ubuntu-22.04 and publishes one AppImage and SHA256SUMS; a tag containing - becomes a prerelease
- [x] #2 The build fails when the tag differs from the Cargo.toml version or CHANGELOG.md has no section for it
- [ ] #3 A manual run builds artifacts and publishes nothing
- [ ] #4 The built binary passes --smoke-exit; provenance attestation still runs
- [x] #5 The old PyInstaller build no longer runs on tags
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
package.yml now builds the Rust AppImage on ubuntu-22.04; gate in scripts/release_notes.sh (tests: crates/romhop/tests/release_notes.rs). README release section updated. AC #1, #3, #4 need a real GitHub run: manual dispatch for #3/#4, first beta tag for #1. packaging/romhop.spec, entry.py, windows/romhop.iss no longer used by CI; kept for the Windows installer task and Python reference.
<!-- SECTION:NOTES:END -->
