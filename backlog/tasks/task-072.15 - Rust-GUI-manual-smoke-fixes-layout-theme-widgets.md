---
id: TASK-072.15
title: 'Rust GUI manual-smoke fixes: layout, theme, widgets'
status: Done
assignee: []
created_date: '2026-12-21 11:58'
updated_date: '2026-12-21 12:11'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-smoke-fixes
dependencies: []
references:
  - docs/superpowers/handoffs/2026-12-21-rust-gui-smoke-fixes.md
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
priority: high
ordinal: 115000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bugs found by the user's first manual desktop run of romhop gui (2026-12-21, fake services). All are reproducible with fakes; no real services needed. Handoff: docs/superpowers/handoffs/2026-12-21-rust-gui-smoke-fixes.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Gallery never renders under the detail panel: columns come from the gallery's own width, not window.viewport_size()
- [x] #2 Detail panel takes no space and draws nothing when no rom is focused
- [x] #3 First frame uses the correct theme (system dark => dark); OS appearance changes re-resolve theme via observe_window_appearance
- [x] #4 Sync bar: one toggle button that is the status (no duplicate label text); green/gray lamp kept
- [x] #5 Gallery tile: platform pill and Downloaded ribbon never overlap at any tile width
- [x] #6 Open containing folder opens the dir; missing dir / xdg-open non-zero exit shows an activity error instead of silent no-op
- [x] #7 Settings action bar (Cancel/Save/Scan/Upload/Run setup wizard) pinned at bottom, form scrolls above it
- [x] #8 Shared checkbox widget in widgets/; upload dialog and wizard scan row use it instead of [ ]/[x] text
- [x] #9 Upload dialog supports shift-click range selection (reuse GalleryVm::click logic, moved to a shared selection helper)
- [x] #10 Wizard finish logs an activity entry (e.g. Connected to <host>); sync toggle on/off logs one
- [x] #11 cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21: implemented on rust-rewrite 67964ed..633be45 (not pushed). cargo test --workspace 328 pass, clippy clean, Opus-reviewed. ACs code-verified only; manual desktop smoke (cargo run -p romhop -- gui) still pending before Done. Deviations: upload row/wizard label text not clickable (checkbox only, avoids shift-click clash); sync last-file message kept as dim clickable text next to toggle.

2026-12-21: user manual desktop smoke passed, all 10 items confirmed.
<!-- SECTION:NOTES:END -->
