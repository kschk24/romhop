---
id: TASK-084.11
title: 'A: Publish 0.2.0-beta.1 for Linux and test the update by hand'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
labels:
  - rust-cutover
dependencies:
  - TASK-084.02
  - TASK-084.04
  - TASK-084.07
  - TASK-084.08
  - TASK-084.09
  - TASK-084.10
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 176000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Claude prepares. The user bumps the version, pushes the tag and does the manual test.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The user published 0.2.0-beta.1 as a prerelease
- [ ] #2 v0.1.4 with prereleases enabled updated to it by clicking Update; the app reopened with settings and token intact and showed What's new
- [ ] #3 v0.1.4 with prereleases disabled was not offered the beta
- [ ] #4 A second beta was installed through the Rust updater
<!-- AC:END -->
