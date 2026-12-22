---
id: TASK-072.01
title: 'Rust GUI seam: ui-model crate, shell, theme, widget stubs, e2e'
status: Done
assignee: []
created_date: '2026-12-21 02:24'
updated_date: '2026-12-21 03:49'
labels:
  - rust-rewrite
  - rust-gui
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
priority: high
ordinal: 101000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Orchestrator-built seam. New gpui-free crate romhop-ui-model (service traits per domain, Fake* impls, typed events, view-models), romhop-gui shell (window, routing, dialog host, Platform trait with Linux impl + cfg(windows) stub), theme tokens (light/dark), shared widget signatures (working button + dialog frame), fakes-driven e2e test + one Xvfb smoke test, CI job with xvfb (Spec §6 Phase 2, decisions §11.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 romhop-ui-model builds without gpui; traits, events and Fakes exist for every domain
- [ ] #2 Shell opens a window with fakes, routes between screens, hosts dialogs
- [ ] #3 Platform trait: Linux impl real, cfg(windows) stub returns Unsupported
- [ ] #4 Theme tokens light+dark, auto-follow system with override
- [ ] #5 e2e test in ui-model drives wizard -> library -> selection -> download events -> sync toggle; 1 Xvfb smoke test passes in CI
<!-- AC:END -->
