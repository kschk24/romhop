---
id: TASK-084.16
title: 'B: CI upgrade test from v0.1.4 on Windows'
status: Done
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-25 19:55'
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
- [x] #1 CI installs the real v0.1.4 setup, writes settings, caches and a token, then runs the Rust setup with v0.1.4's flags
- [x] #2 It checks exit code, installed version, settings, caches, token and that _internal is gone
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. scripts/upgrade_test.ps1, the Windows twin of upgrade_test.sh: real v0.1.4 setup, settings, caches and token, app left running, then the new setup with v0.1.4's flags. 2. Check exit code, version, settings, caches, that the new version sends the old token, and that _internal is gone. 3. Job upgrade-windows in package.yml; release needs it.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-23: scripts/upgrade_test.ps1 and job upgrade-windows written. Not run yet: needs a package.yml run on GitHub.

2026-12-25: job upgrade-windows passed in the package runs of v0.2.0-beta.5 and v0.2.0-beta.6. Merged with #11.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
CI installs the released v0.1.4 on Windows, runs the new setup the way its updater does, and checks version, settings, caches, token and leftovers. A release needs this job to pass.
<!-- SECTION:FINAL_SUMMARY:END -->
