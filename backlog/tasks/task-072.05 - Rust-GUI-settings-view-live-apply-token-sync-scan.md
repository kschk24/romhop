---
id: TASK-072.05
title: 'Rust GUI: settings view (live apply, token, sync, scan)'
status: Done
assignee: []
created_date: '2026-12-21 02:24'
updated_date: '2026-12-21 03:49'
labels:
  - rust-rewrite
  - rust-gui
dependencies:
  - TASK-072.01
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
priority: high
ordinal: 105000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Settings view from config SCHEMA, token field (keyring, blank=keep), sync toggle, scan button, live apply without restart, Cancel/Esc discard (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Form generated from schema
- [ ] #2 Token never in ini
- [ ] #3 Live apply updates running services
- [ ] #4 Ported tests pass
<!-- AC:END -->
