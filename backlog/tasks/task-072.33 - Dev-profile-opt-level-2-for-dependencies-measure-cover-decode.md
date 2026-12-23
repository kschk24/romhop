---
id: TASK-072.33
title: Dev profile opt-level 2 for dependencies + measure cover decode
status: Done
assignee: []
created_date: '2026-12-22 01:03'
updated_date: '2026-12-23 01:33'
labels:
  - rust-gui-p3
dependencies:
  - TASK-072.32
references:
  - docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
parent_task_id: TASK-072
ordinal: 140000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-072.24 AC#1/#4 deferred past the swarm run. Add [profile.dev.package."*"] opt-level = 2 to root Cargo.toml; measure before/after. Spec: docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Root Cargo.toml has the profile; workspace builds
- [ ] #2 Before/after cover decode and scroll timing recorded in task notes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Bench (temporary test, 40x thumbnail() of a 600x800 PNG to 300x400, dev profile): before 6.17-6.24 s = ~155 ms/cover; after opt-level=2 for deps 0.53 s = 13.2 ms/cover (~12x). First rebuild ~31 CPU-min user time. Scroll timing NOT measured (needs interactive GUI) so AC#2 left unticked.

2026-12-22 missing: only AC#2 scroll timing (decode timing recorded). Needs the running GUI; can be measured together with TASK-072.24 AC#4.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent. AC #2 stays unticked: no scroll timing was recorded.
<!-- SECTION:FINAL_SUMMARY:END -->
