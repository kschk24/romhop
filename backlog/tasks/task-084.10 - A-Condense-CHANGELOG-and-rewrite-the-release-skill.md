---
id: TASK-084.10
title: 'A: Condense CHANGELOG and rewrite the release skill'
status: To Do
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 15:32'
labels:
  - rust-cutover
dependencies:
  - TASK-077.17
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: medium
ordinal: 175000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Unreleased section has about 6,500 words of developer notes and would be shown to users in the What's new dialog. The romhop-release skill still describes the Python process.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Unreleased is a short, user-facing text without task numbers or module names, and says that the app was rewritten
- [ ] #2 The user approved the text
- [ ] #3 The romhop-release skill covers the Cargo.toml version, beta tags, condensing the changelog, user sign-off and the new CI checks
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Unreleased section rewritten for users (categories, no task ids, no internals), compared against v0.1.4. Waiting for user approval. release skill rewrite still open.

User approved the Unreleased text on 2026-12-22. Older sections stay as they are.
<!-- SECTION:NOTES:END -->
