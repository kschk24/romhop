---
id: TASK-076.01
title: 'Adapter audit: find use-case logic outside the Service Layer'
status: To Do
assignee: []
created_date: '2026-12-21 12:52'
updated_date: '2026-12-21 12:54'
labels:
  - rust-rewrite
  - core-dedup
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
ordinal: 121000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Read-only audit. Compare driving adapters pairwise per use case and list logic that belongs in romhop-core's Service Layer.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Pairwise compare cmd_*.rs vs real/*.rs for download, upload, sync, pull, scan, login/settings, config
- [ ] #2 vm/settings.rs + vm/wizard.rs vs cmd_config.rs + core config.rs checked (field render/parse, expanduser, roms_root rule; overlaps TASK-072.14 AC#12)
- [ ] #3 Remaining vm/* checked for business rules (summary text, conflict semantics, error wording)
- [ ] #4 Error describing unified plan: CLI http_error, core friendly_download_error, GUI svc_err
- [ ] #5 Path computing checked: upload session file, mapping cache, cover cache, config path computed once in core
- [ ] #6 GUI-only code (platform/autostart_linux.rs, notify) confirmed as driven adapters, not shared logic
- [ ] #7 Findings in task notes, one line each: adapters involved, what drifts, proposed Service Layer function; reviewed by Opus
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21 pre-audit (from 076.02 agent): AC#1 pairwise service compare done. download/upload/sync drifted -> fixed in 076.02. pull: no move (selection + conflict UI only). scan: no move (preview/apply vs run_scan = input policy). login/settings: no move (CLI stores token+url; GUI ping + empty-field checks). Remaining: AC#2-#7 (vm/*, error describers, paths, GUI-only code).
<!-- SECTION:NOTES:END -->
