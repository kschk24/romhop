---
id: TASK-084.07
title: 'A: What''s new dialog after updates and in Settings'
status: Done
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 14:34'
labels:
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: medium
ordinal: 172000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Show CHANGELOG.md in the app so users see what changed. The version-seen rule belongs in romhop-core or romhop-ui-model, not in the widget.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Shows the full history, newest first, in one scrollable dialog that works offline and by keyboard
- [x] #2 Opens once after an update, including the upgrade from Python v0.1.4; never on a fresh install
- [x] #3 After a start in the tray it opens only when the window is shown
- [x] #4 Settings Tools panel has a What's new button that opens the same dialog
- [x] #5 Headings, lists, bold, code and links from CHANGELOG.md are readable, with no raw Markdown markers
- [x] #6 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
What's new dialog: rule in romhop_core::whats_new (version in <data_dir>/whats_new_seen), Markdown blocks in ui-model vm::whats_new (pulldown-cmark, CHANGELOG.md built in), view in romhop-gui screens/whats_new. Verified: cargo test --workspace, clippy (Linux + windows-gnu check), headless screenshots in both sizes/themes. Release note text is still the raw Unreleased section; TASK-084.10 condenses it.
<!-- SECTION:FINAL_SUMMARY:END -->
