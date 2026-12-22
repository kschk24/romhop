---
id: TASK-072.16
title: Rust GUI RomM connection status lamp
status: Done
assignee: []
created_date: '2026-12-21 11:58'
updated_date: '2026-12-22 01:25'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-smoke-fixes
  - rust-gui-p3
dependencies:
  - TASK-072.14
references:
  - docs/superpowers/handoffs/2026-12-21-rust-gui-smoke-fixes.md
parent_task_id: TASK-072
priority: medium
ordinal: 116000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bottom bar shows whether the RomM server is reachable. Only meaningful once real services are wired (TASK-072.14 AC#1); fakes always report OK. Handoff: docs/superpowers/handoffs/2026-12-21-rust-gui-smoke-fixes.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 New connection state (Unknown/Checking/Ok/Error) in romhop-ui-model, reusing StatusClass + class_color + lamp from screens/sync.rs
- [x] #2 Checked at startup, after settings save/wizard finish, and when library load fails; tooltip/label shows host + last error
- [x] #3 Clicking the lamp opens Settings; state change logged to activity
<!-- AC:END -->
