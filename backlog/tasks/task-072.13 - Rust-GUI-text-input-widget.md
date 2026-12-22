---
id: TASK-072.13
title: 'Rust GUI: text-input widget'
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
priority: medium
ordinal: 113000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Hand-built or gpui-component text input widget (builder decides, notes why): single-line, masked mode for token, selection, clipboard, IME basics (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Single-line + masked modes
- [ ] #2 Used by settings, filter bar, wizard
- [ ] #3 Builder notes crate choice rationale
<!-- AC:END -->
