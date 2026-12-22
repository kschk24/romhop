---
id: TASK-076.06
title: 'Core: one typed error description for RomM failures'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:29'
updated_date: '2026-12-22 09:53'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-076.04
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
priority: high
ordinal: 190000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The same RomM failure is worded in core http_error::describe, core friendly_download_error, cmd_download (list_error_message, download_error_message) and vm/wizard.rs failure_text. The GUI can show the CLI advice 'Re-run romhop login', and the wizard recognises errors by the start of the message text. Proposed: core returns a typed description (unauthorized, no files, HTTP status, unreachable, missing scope); each frontend words it once.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 No GUI text names a CLI command
- [x] #2 No code matches on the text of an error message to find its kind
- [x] #3 Each frontend has one place that words RomM failures
- [x] #4 CLI output is unchanged
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
core http_error returns typed Failure (classify/classify_download); CLI words it in http_error.rs, GUI in vm/failure.rs; friendly_download_error and ItemFailed.message removed; UploadEvent.needs_scan replaces the CLI command in the core message. cargo test --workspace (557) and clippy pass.
<!-- SECTION:FINAL_SUMMARY:END -->
