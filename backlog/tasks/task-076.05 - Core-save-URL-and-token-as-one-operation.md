---
id: TASK-076.05
title: 'Core: save URL and token as one operation'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:29'
updated_date: '2026-12-22 09:51'
labels:
  - rust-rewrite
  - core-dedup
dependencies:
  - TASK-076.04
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-076
priority: high
ordinal: 189000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
cmd_login stores the token first and leaves settings untouched when the keyring fails. The wizard (vm/wizard.rs persist) and the Settings screen (gui/screens/settings.rs) save settings first, so a keyring failure leaves a half-finished save. Proposed: core save_connection used by all three, token first.

From the TASK-076.01 audit (read at commit 7435c61).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 When the token cannot be stored, settings.ini is unchanged after CLI login, wizard Finish and Settings save
- [x] #2 A blank token in wizard or Settings keeps the stored one
- [x] #3 Tests cover a failing token store for CLI and GUI
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
core connect::save_connection (token first, typed SaveError) used by CLI login, wizard and Settings; SettingsService::set_token replaced by save_connection. Failing-token-store tests for CLI (cmd_login) and GUI (tests/real.rs). cargo test --workspace and clippy pass.
<!-- SECTION:FINAL_SUMMARY:END -->
