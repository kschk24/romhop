---
id: TASK-074
title: 'Rust GUI: remove downloaded game from local library'
status: Done
assignee: []
created_date: '2026-12-21 12:00'
updated_date: '2026-12-22 01:25'
labels:
  - rust-rewrite
  - gui
  - rust-gui-p3
dependencies: []
ordinal: 118000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Add a 'Remove from local library' action for downloaded games (detail panel + multi-select). Deletes the local ROM file(s) and its mapping cache entry, so the downloaded ribbon goes away. Confirmation strength depends on data-loss risk: if the game also exists on the RomM server, a normal confirm dialog is enough (can re-download). If the game is NOT on the server (local-only / unmatched scan), deleting loses it for good: require a second step, e.g. checkbox 'I understand this cannot be undone' or typing the game name.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Remove action available for downloaded games, single and batch
- [x] #2 Deletes local files + mapping_cache entry; gallery ribbon/state updates live
- [x] #3 Game on RomM server: single confirm dialog
- [x] #4 Game not on server: second confirmation (checkbox or type-to-confirm) before delete is enabled
- [x] #5 Save files/states are not deleted unless explicitly chosen
- [x] #6 Deletion errors (permission, missing file) shown, no crash
<!-- AC:END -->
