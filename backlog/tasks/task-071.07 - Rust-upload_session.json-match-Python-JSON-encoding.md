---
id: TASK-071.07
title: 'Rust upload_session.json: match Python JSON encoding'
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
ordinal: 99000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rust upload_session save() writes compact serde_json::to_string. Python json.dump writes ASCII-escaped indented JSON. fsutil::to_json_ascii_pretty already exists. Use it so files are byte-compatible across implementations.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 save() uses fsutil::to_json_ascii_pretty
- [x] #2 Test: non-ASCII file_name is escaped as in Python
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
d8fc803 + cc9cc3c: task premise wrong — Python upload_session uses plain json.dumps (compact), not indent. Added fsutil::to_json_ascii_compact and used it instead of to_json_ascii_pretty (AC1 superseded). Key order still differs: serde_json Value sorts keys (no preserve_order).
<!-- SECTION:NOTES:END -->
