---
id: TASK-040
title: >-
  Keyring-only token: detect non-persisting backend on desktop, warn
  session-only instead of silent loss
status: To Do
assignee: []
created_date: '2026-06-22 16:18'
updated_date: '2026-12-22 08:02'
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
- [ ] #1 Saving a token reads it back and returns a typed error when it was not stored, including the case where the keyring reports success
- [ ] #2 CLI login and setup, the GUI wizard and GUI settings show a clear warning that the token lasts only for this session; the GUI session keeps working
- [ ] #3 Reading a token is unchanged
- [ ] #4 Tests with a fake store cover stored, silently not stored and no keyring
- [ ] #5 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->



## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Decision settled via grill-with-docs 2026-06-25 (ADR 0004). Was ready-for-human (blocked on fallback-policy choice); policy now decided = keyring-only + session-only-warn, so this is delegatable. TASK-058 (env-var fallback) closed/archived as out-of-scope by the same decision.
<!-- SECTION:NOTES:END -->
