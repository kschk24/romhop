---
id: TASK-084.03
title: 'A: Diagnostic logging in the Rust app'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 13:17'
labels:
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 168000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rust has no logging. Port the behaviour of the Python app (TASK-030, TASK-032) so failed updates and beta bugs can be diagnosed.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 CLI and GUI write a rotating log file with the API token redacted
- [x] #2 CLI -v shows detailed output
- [x] #3 Settings has a detailed-logging toggle, Open log folder and Export logs
- [x] #4 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. romhop-core: paths::log_dir (platformdirs user_log_dir); new diag module: log-crate logger, rotating file (1 MB x 5), redaction (token, Bearer, RomM host, home), stderr only with -v, level switch, export_logs zip
2. Instrument core seams: settings load, RomM requests, download, sync watch, pull conflicts
3. CLI: global -v; bin initialises logging for CLI and GUI, logs top-level errors and panics
4. UI: SettingsService log_dir/export_logs; Open log folder + Export logs in the Tools section; debug toggle applies on save
5. Tests, CHANGELOG Unreleased
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented: romhop_core::diag (own logger on the log facade), paths::log_dir, core seams instrumented, CLI -v, Settings Tools buttons. Verified: workspace tests + clippy (Linux and windows-gnu), CLI run with isolated XDG dirs. AC 3 open until the user has clicked Open log folder / Export logs in the GUI. Python purged the log dir on uninstall; Rust has no uninstall yet (see TASK-084.06).

User confirmed Open log folder and Export logs work in the GUI (2026-12-22).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Redacted rotating log for CLI and GUI (romhop_core::diag), -v flag, Open log folder and Export logs in Settings. Tests and clippy pass; buttons checked by hand.
<!-- SECTION:FINAL_SUMMARY:END -->
