---
id: TASK-077.01
title: 'Redesign: theme tokens, type sizes and bundled font'
status: In Progress
assignee: []
created_date: '2026-12-22 02:44'
updated_date: '2026-12-23 01:33'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies: []
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: high
ordinal: 142000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
All later tasks draw with these tokens. Adds the new color tokens, radius_sm, font sizes and scrim to theme.rs, and ships JetBrains Mono so the app looks the same on every machine.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §3
Mockups: docs/design/screens/widgets.svg, docs/design/screens/widgets-light.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Theme has every token from spec §3.1 and §3.2 with the listed hex values in all six themes
- [x] #2 tests/theme.rs measures every text pair of §3.4 at 4.5:1 or better and every edge pair at 3:1 or better in all six themes
- [x] #3 The GUI renders in JetBrains Mono Regular and Bold on a machine without that font installed
- [x] #4 // in a URL shows as two slashes (ligatures off)
- [ ] #5 OFL.txt is in the repo and in the AppImage and Windows packages
- [ ] #6 If the font cannot be loaded the app logs it and starts with the system font
- [x] #7 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Tokens, bundled JetBrains Mono 2.304, contrast tests. AC3/4/6 need a visual check; AC5: packaging scripts copy OFL.txt, packages not built. Note: AppImage/Windows packages ship the Python app, not the Rust binary.

2026-12-23: closed on the user's word that the hand test is done; not observed by the agent. (AC #3, #4). Still open: AC #5 Windows package (TASK-084.15), AC #6 a font load failure only goes to stderr, not the diagnostic log.
<!-- SECTION:NOTES:END -->
