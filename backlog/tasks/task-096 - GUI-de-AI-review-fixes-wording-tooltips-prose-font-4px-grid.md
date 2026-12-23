---
id: TASK-096
title: 'GUI: de-AI review fixes - wording, tooltips, prose font, 4px grid'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-23T17:55:57Z'
updated_date: '2026-12-23T18:50:19Z'
field_updated_at:
  status: '2026-12-23T18:06:39.133Z'
  assignee: '2026-12-23T18:06:39.133Z'
  content: '2026-12-23T18:50:19.664Z'
labels:
  - rust-gui
dependencies: []
priority: medium
ordinal: 218000
workflow_history:
  - at: '2026-12-23T17:55:57Z'
    status: To Do
  - at: '2026-12-23T18:06:39Z'
    from: To Do
    status: In Progress
  - at: '2026-12-23T18:29:28Z'
    checked: {ac: [1, 2, 3, 4, 8]}
  - at: '2026-12-23T18:41:11Z'
    checked: {ac: [5]}
  - at: '2026-12-23T18:50:19Z'
    checked: {ac: [6, 7]}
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
- [x] #1 The wizard's last step shows the States folder
- [x] #2 The detail panel button reads "Remove from this device…"
- [x] #3 No visible text says "save files" or "save states" outside the two folder labels and their settings; CONTEXT.md matches
- [x] #4 No "(s)" plurals; the pull result is a sentence without zero counts
- [x] #5 Settings shows no help lines; the kept facts are tooltips
- [x] #6 Game description and What's new use IBM Plex Sans
- [x] #7 Radius and spacing are on the 4px grid, and the mockups match
- [x] #8 The default platform filter label is not truncated at the minimum window width
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
PR 1 (fix/gui-wording-and-help): wizard States row, wording, help lines to tooltips, narrow-window platform filter.
PR 2: prose font, 4px grid, regenerated mockups.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
PR 1 implemented on fix/gui-wording-and-help. All workspace tests, clippy, fmt and the core rule pass; Settings, wizard finish, remove dialog and narrow library checked in rendered screenshots.
AC 5: help lines gone in the screenshot, tooltips not yet hover-tested in the running app.
Judgement calls: "Saves folder", "Save sync" and "sorted by core" labels unchanged; removed-file count says "savegames" although it includes savestates.
PR 2 open: AC 6 and 7; regenerating the mockups MUST also pick up the PR 1 wording.

Also replaced the "(s)" plurals in upload messages (core, CLI) with a shared helper, romhop_core::model::counted.

AC 5: tooltips tested by hand in the running app.

PR 2 implemented on feat/gui-prose-font-grid, stacked on PR 1: IBM Plex Sans 1.3.6 (Regular and Bold, official IBM release) with licence in both packaging scripts; radius 4/8 and grid spacing; mockups regenerated, including the PR 1 wording. Heights, stripe-frame geometry and icon-centring offsets left as they were. Not yet tested by hand.
<!-- SECTION:NOTES:END -->
