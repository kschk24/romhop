---
id: TASK-062
title: Group GUI injected callables into a typed AppServices container
status: To Do
assignee: []
created_date: '2026-06-25 18:01'
updated_date: '2026-12-23 01:33'
labels:
  - architecture-analysis
  - Enhancement
dependencies: []
priority: low
ordinal: 83000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Source: architecture review (rhanalysis2/3). gui/app.run() injects a long flat list of unrelated callables (rom_provider, download_action, sync_watch_fn, cover_provider, scan_action, platform_label...) into MainWindow. A single typed dataclass (AppServices) keeps constructor signatures stable, makes adding/removing a service one-line, and documents the GUI<->core contract. Composition root stays the single place (app.run()); tests build a fake AppServices instead of passing N fakes positionally.

Opportunistic / low risk — do when next touching app.run() wiring. Pure refactor, no behavior change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An AppServices dataclass holds the injected core callables with typed fields
- [ ] #2 MainWindow + workers take AppServices instead of N loose callables
- [ ] #3 app.run() is still the single composition root; no widget imports core
- [ ] #4 GUI tests construct a fake AppServices; full suite green
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-22 status: not done. Targets the Python GUI (gui/app.run), which TASK-084.21 removes. The Rust GUI already has a typed AppServices (romhop-ui-model/src/services.rs). Candidate for archiving as obsolete.

2026-12-23: dropped. It targets the removed Python GUI.
<!-- SECTION:NOTES:END -->
