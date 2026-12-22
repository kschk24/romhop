---
id: TASK-076
title: 'Hexagonal core: Service Layer owns every shared use case'
status: To Do
assignee: []
created_date: '2026-12-21 12:52'
labels:
  - rust-rewrite
  - core-dedup
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
priority: high
ordinal: 120000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rust rewrite follows Hexagonal Architecture (Ports and Adapters). romhop-core's Service Layer must offer every application operation (use case) as ONE function. Driving adapters (romhop-cli cmd_*.rs, romhop-ui-model src/real/*.rs) only pick inputs and map core events/results to text or AppEvents: no loops, skip decisions, cache seeding, path computing or error wording. Driven adapters (RomM HTTP client, keyring TokenStore, filesystem) sit behind ports (traits). vm/* holds presentation state only. Logic one adapter needs and another duplicates = bug (DRY).

Trigger 2026-12-21: GUI real services re-implemented the CLI download loop around download_rom and lost the already-local skip; upload platform-create + session path also duplicated.

Plan: A audit -> B download/upload fix (in flight) -> fix subtasks per audit finding group -> Z guard.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Audit done and every finding has a fix subtask or a documented won't-fix
- [ ] #2 No use-case orchestration remains in cmd_*.rs or real/*.rs
- [ ] #3 Architecture rule documented and guarded (subtask Z)
<!-- AC:END -->
