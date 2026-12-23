---
id: TASK-096
title: 'GUI: de-AI review fixes - wording, tooltips, prose font, 4px grid'
status: To Do
assignee: []
created_date: '2026-12-23T17:55:57Z'
labels:
  - rust-gui
dependencies: []
priority: medium
ordinal: 218000
workflow_history:
  - at: '2026-12-23T17:55:57Z'
    status: To Do
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Outcome of a UI review (2026-12-23); every point was decided by the maintainer. One task, MAY ship as several pull requests; the grid pass SHOULD be its own.

1. Wizard: the last step lists RomM, ROMs and Saves. Add States (romhop-ui-model/src/vm/wizard.rs, summary).
2. Wording:
   - "Remove from library…" -> "Remove from this device…" (screens/detail.rs).
   - Sentences and buttons say "savegames" and "savestates": GUI, CLI text, CONTEXT.md. The "Saves folder" / "States folder" labels and config keys stay.
   - Real plurals instead of "save file(s)" / "error(s)" (vm/remove.rs).
   - Pull result as a sentence instead of "Written: 3  Skipped: 1  Kept: 2", e.g. "3 downloaded, 1 already up to date, 2 kept from this device"; zero counts left out; failed and missing covered too (vm/conflict.rs, summary_line).
3. Help lines: remove the visible ones under Settings fields and Tools buttons. Facts worth keeping (keyring, what Scan does) become tooltips on the label or button; repeats of the label are deleted. The wizard keeps its text. Tooltips are hover-only today, so keyboard users will not see these.
4. Font: bundle IBM Plex Sans (OFL, with licence) for the game description and What's new only. Everything else stays JetBrains Mono.
5. 4px grid: radius 3/6 -> 4/8 (theme.rs), off-grid spacing moves to the grid; update docs/design/screens/kit.py and regenerate the mockups. 1px lines, line heights and tiny decorative shapes (scrollbar, theme card preview) stay.
6. Narrow window: the platform filter reads "All platfor…". Widen it, narrow the search field. Long platform names MAY still truncate.

Not changing: "·" separators, the three tab colors, window buttons on the stripe ends, speed graph, unlabeled connection dot in the narrow window, 1px borders.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The wizard's last step shows the States folder
- [ ] #2 The detail panel button reads "Remove from this device…"
- [ ] #3 No visible text says "save files" or "save states" outside the two folder labels and their settings; CONTEXT.md matches
- [ ] #4 No "(s)" plurals; the pull result is a sentence without zero counts
- [ ] #5 Settings shows no help lines; the kept facts are tooltips
- [ ] #6 Game description and What's new use IBM Plex Sans
- [ ] #7 Radius and spacing are on the 4px grid, and the mockups match
- [ ] #8 The default platform filter label is not truncated at the minimum window width
<!-- AC:END -->
