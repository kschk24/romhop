---
id: TASK-076.04
title: 'Core: one connect rule for CLI and GUI'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:29'
updated_date: '2026-12-22 09:47'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-086
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
priority: high
ordinal: 188000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Checking for a URL and token and building the client is repeated in cmd_download, cmd_sync, cmd_pull, cmd_scan (client_for) and real/mod.rs (connect). vm/wizard.rs should_auto_launch and the unused core config::is_configured hold two more versions. They drift: the GUI treats an empty token as missing, the CLI accepts it. Proposed: core connect(settings, token) with typed errors for missing URL and missing token; each frontend words them.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 CLI and GUI build the authenticated client through one core function
- [x] #2 An empty stored token counts as not logged in in both
- [x] #3 should_auto_launch and is_configured are replaced by the same rule or removed
- [x] #4 Only one helper extracts the host from a URL, and user:password in the URL never appears in the connection tooltip or activity log (vm/connection.rs host_of keeps it, vm/activity.rs url_host drops it)
- [x] #5 CLI text and exit codes for a missing login are unchanged
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
core connect::{check,connect} is the one login rule; CLI shares cmd_scan::client_for, GUI Shared::connect and should_auto_launch use it; is_configured and host_of removed (activity::url_host drops credentials). cargo test --workspace and clippy pass.
<!-- SECTION:FINAL_SUMMARY:END -->
