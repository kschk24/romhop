---
id: TASK-084.09
title: 'A: CI upgrade test from v0.1.4 on Linux'
status: Done
assignee: []
created_date: '2026-12-22 08:02'
updated_date: '2026-12-22 14:53'
labels:
  - rust-cutover
dependencies:
  - TASK-084.08
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 174000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Protects the upgrade path against later installer changes.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 CI installs the real v0.1.4 AppImage, writes settings and caches, then runs the Rust AppImage the way v0.1.4 does
- [x] #2 It checks exit code, installed version, settings, caches, link and desktop entry
- [x] #3 It checks that a failed preflight leaves v0.1.4 installed
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
scripts/upgrade_test.sh + package.yml job 'upgrade' (ubuntu-24.04); release needs it. Real v0.1.4 AppImage in a throwaway HOME, null keyring (CI has none). Failed preflight = no display. Verified by manual package run 51085754371.
<!-- SECTION:FINAL_SUMMARY:END -->
