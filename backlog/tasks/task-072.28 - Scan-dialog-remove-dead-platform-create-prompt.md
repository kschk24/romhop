---
id: TASK-072.28
title: 'Scan dialog: remove dead platform-create prompt'
status: Done
assignee: []
created_date: '2026-12-22 01:03'
updated_date: '2026-12-22 01:06'
labels:
  - rust-gui-p3
dependencies:
  - TASK-072.27
references:
  - docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
parent_task_id: TASK-072
ordinal: 135000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
core resolve_jobs creates platforms itself, so ScanVm::missing_platform/platform_create_prompt and the dialog notice never fire. Remove them. Spec: docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 missing_platform, platform_create_prompt and the dialog notice removed with their tests
- [x] #2 No dead code left; fmt, clippy -D warnings, tests green
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Removed platform_prompt state, missing_platform, current_slug, platform_create_prompt, dialog notice, test assertion.
<!-- SECTION:NOTES:END -->
