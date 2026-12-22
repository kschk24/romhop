---
id: TASK-071
title: 'Rust phase 2 follow-ups: sync/pull/upload parity gaps'
status: Done
assignee: []
created_date: '2026-12-20 21:02'
updated_date: '2026-12-21 02:02'
labels:
  - rust-rewrite
  - rust-phase2-followups
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
priority: medium
ordinal: 92000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Batch of gaps left after Rust rewrite phase 2 (sync/pull/upload slices, branch rust-rewrite @7cd8db7). Each subtask is a small, independent parity fix or missing test versus the Python app. Work them as one batch. Design spec: docs/superpowers/specs/2026-11-30-rust-rewrite-design.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 All subtasks Done
- [x] #2 cargo test passes on rust-rewrite
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
All 7 subtasks merged on rust-rewrite (68d16eb..HEAD); cargo test --workspace green, clippy clean.
<!-- SECTION:NOTES:END -->
