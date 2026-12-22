---
id: TASK-076.01
title: 'Adapter audit: find use-case logic outside the Service Layer'
status: Done
assignee: []
created_date: '2026-12-21 12:52'
updated_date: '2026-12-22 08:29'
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
- [x] #2 vm/settings.rs + vm/wizard.rs vs cmd_config.rs + core config.rs checked (field render/parse, expanduser, roms_root rule; overlaps TASK-072.14 AC#12)
- [x] #3 Remaining vm/* checked for business rules (summary text, conflict semantics, error wording)
- [x] #4 Error describing unified plan: CLI http_error, core friendly_download_error, GUI svc_err
- [x] #5 Path computing checked: upload session file, mapping cache, cover cache, config path computed once in core
- [x] #6 GUI-only code (platform/autostart_linux.rs, notify) confirmed as driven adapters, not shared logic
- [x] #7 Findings in task notes, one line each: adapters involved, what drifts, proposed Service Layer function; reviewed by Opus
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21 pre-audit (from 076.02 agent): AC#1 pairwise service compare done. download/upload/sync drifted -> fixed in 076.02. pull: no move (selection + conflict UI only). scan: no move (preview/apply vs run_scan = input policy). login/settings: no move (CLI stores token+url; GUI ping + empty-field checks). Remaining: AC#2-#7 (vm/*, error describers, paths, GUI-only code).

2026-12-22 audit finished, read at 7435c61 (rust-rewrite = rust-gui-redesign). Done by Opus. Findings (adapters: drift -> proposed core function):
- real/upload.rs: BUG, candidates() locks platform names twice and never returns -> TASK-086
- cmd_download/sync/pull/scan + real/mod.rs + vm/wizard.rs: empty token accepted by CLI, rejected by GUI -> connect (TASK-076.04)
- cmd_login vs vm/wizard.rs persist + screens/settings.rs: token first vs settings first -> save_connection (TASK-076.05)
- http_error + friendly_download_error + cmd_download + vm/wizard.rs: several wordings, GUI shows CLI advice, text matching -> typed description (TASK-076.06)
- roms_root_problem vs vm/wizard.rs: CLI sentence cut apart -> typed RomsRootIssue (TASK-076.07)
- cmd_scan vs real/misc.rs: usable-folder check only in GUI -> check in preview_scan (TASK-076.08)
- real/library.rs: removal loop, cover cache, year parsing -> remove_games, cover_bytes, year_of (TASK-076.09)
- real/download.rs: duplicate check, queue lookup -> push_roms, resolve_queue (TASK-076.10)
- real/* + gui/covers.rs: paths built outside core, thumbnail rules copied -> paths (TASK-076.11)
- vm/connection.rs host_of vs vm/activity.rs url_host: host_of keeps user:password -> keep url_host (AC in TASK-076.04)
No move needed: vm/settings.rs and cmd_config.rs already use core render_field/set_value/expanduser; other vm/* is presentation state and wording; summary texts and conflict handling differ per frontend on purpose; platform/autostart_linux.rs and notify.rs are driven adapters with GUI use only.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Audit complete: one confirmed bug (TASK-086) and eight moves into core (TASK-076.04 to TASK-076.11). Read-only on the repo; the bug was reproduced with a test in a temp copy.
<!-- SECTION:FINAL_SUMMARY:END -->
