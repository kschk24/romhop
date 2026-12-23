---
id: TASK-084.04
title: 'A: Updater in romhop-core (GitHub Releases, Linux apply)'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-23 01:33'
labels:
  - rust-cutover
dependencies:
  - TASK-084.03
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 169000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Replace the RealUpdate stub in crates/romhop-ui-model/src/real/misc.rs. The whole use case lives in romhop-core; RealUpdate only maps events. Reference: src/romhop/update.py. Windows apply is part of the Windows installer task.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Finds newer stable releases, and prereleases only when update_include_prereleases is on; beta versions sort correctly
- [x] #2 Does nothing in development builds or when the install folder is not writable
- [x] #3 Streams the installer to disk and refuses it when SHA256SUMS or its entry is missing or does not match; verifies again right before running it
- [x] #4 Restart now installs and reopens the app; Later installs on the next full quit; closing to the tray does not install
- [x] #5 The download queue's update barrier installs and restarts, and queued downloads resume afterwards
- [x] #6 Failures are logged and shown in the banner with Try again; tests use fakes and no network
- [x] #7 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. romhop-core update.rs: feed check (semver, prereleases), installed+writable gate, stream to cache + SHA256SUMS verify, re-verify before running, relaunch after old process exits
2. UpdateService: add apply_on_quit; RealUpdate only maps events
3. UpdateVm: barrier install restarts automatically once staged
4. GUI: restart emits Quit; run_with installs staged update after the event loop returns
5. Linux only; Windows stays unsupported until the Windows installer task
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented romhop_core::update (Updater) + RealUpdate mapping, apply_on_quit, auto-restart after queue barrier. 584 tests, Linux clippy, core rule pass. AC 4/5 open: unit-tested up to GUI wiring; end to end needs an installed copy and the new Linux installer (upgrade must exit 0 without starting the app). Updater expects ~/.local/lib/romhop/romhop and relaunches it with 'gui'. Windows: unsupported (installer task). Pre-existing: windows-gnu clippy --all-targets fails in ui-model tests/wizard.rs (unix-only imports).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent.
<!-- SECTION:FINAL_SUMMARY:END -->
