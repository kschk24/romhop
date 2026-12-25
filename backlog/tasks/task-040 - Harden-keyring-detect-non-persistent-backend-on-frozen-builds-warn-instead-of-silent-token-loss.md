---
id: TASK-040
title: >-
  Keyring-only token: detect non-persisting backend on desktop, warn
  session-only instead of silent loss
status: Done
assignee:
  - '@claude'
created_date: '2026-06-22 16:18'
updated_date: '2026-12-24 01:38'
labels:
  - bug
  - keyring
  - rust-cutover
dependencies: []
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
  - docs/adr/0004-keyring-only-token-storage.md
priority: medium
ordinal: 51000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
romhop stores the RomM API token only in the system keyring (docs/adr/0004-keyring-only-token-storage.md). On a Linux desktop without a working keyring service the token may not be stored, and the user has to enter it on every start without an explanation. Detect this when saving in the Rust app (crates/romhop-core/src/token.rs) and warn. The running session keeps working with the token in memory. Rewritten for Rust on 2026-12-22; required for stable 0.2.0.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Saving a token reads it back and returns a typed error when it was not stored, including the case where the keyring reports success
- [x] #2 CLI login and setup, the GUI wizard and GUI settings show a clear warning that the token lasts only for this session; the GUI session keeps working
- [x] #3 Reading a token is unchanged
- [x] #4 Tests with a fake store cover stored, silently not stored and no keyring
- [x] #5 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Core: set_token reads back, Error::TokenNotStored. 2. Core: save_connection still saves settings and returns the reason; SessionToken holds the token for the process. 3. CLI login warns and exits 1; GUI settings and wizard show the warning, services keep the token in memory. 4. CHANGELOG.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Decision settled via grill-with-docs 2026-06-25 (ADR 0004). Was ready-for-human (blocked on fallback-policy choice); policy now decided = keyring-only + session-only-warn, so this is delegatable. TASK-058 (env-var fallback) closed/archived as out-of-scope by the same decision.

2026-12-23: implemented on branch fix/token-not-stored-warning. cargo test --workspace (863 passed), clippy, fmt and core rule pass. CLI login with no Secret Service, checked with the real binary: saves the URL, warns, exits 1. AC #2 open only for CLI setup, which does not exist yet (TASK-084.19).

2026-12-23: AC #2 complete, romhop setup shows the same warning (TASK-084.19). Not yet merged.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Saving a token reads it back; when the keyring did not keep it, CLI login and setup, the wizard and Settings warn, and the GUI session keeps the token in memory. Merged to main in e29e7d6; the setup command part is on feat/setup-command.
<!-- SECTION:FINAL_SUMMARY:END -->
