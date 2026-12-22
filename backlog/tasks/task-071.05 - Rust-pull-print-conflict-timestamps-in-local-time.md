---
id: TASK-071.05
title: 'Rust pull: print conflict timestamps in local time'
status: Done
assignee: []
created_date: '2026-12-20 21:03'
updated_date: '2026-12-21 02:02'
labels:
  - rust-rewrite
  - rust-phase2-followups
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-071
priority: low
ordinal: 97000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rust pull prints conflict times in UTC. Python (src/romhop/pull.py) uses datetime.fromtimestamp, i.e. local time. Match Python.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Local and remote conflict times print in local timezone
- [x] #2 Format matches Python output
- [x] #3 Test pins timezone so it is deterministic
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
e0e78b2: chrono Local, %Y-%m-%d %H:%M. Remote updated_at also converted to local (Python prints raw ISO) per AC1; raw fallback on parse fail.
<!-- SECTION:NOTES:END -->
