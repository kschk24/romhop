---
id: TASK-072.21
title: 'Rust GUI smoke 3: tray Show crash, missing covers, Unselect all'
status: Done
assignee: []
created_date: '2026-12-21 13:16'
updated_date: '2026-12-21 13:38'
labels:
  - rust-rewrite
  - rust-gui
  - rust-gui-smoke-fixes
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
priority: high
ordinal: 128000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Smoke 2026-12-21 (real services, isolated XDG). 1) Close to tray, tray 'Show window' -> panic gpui entity_map.rs:192 'cannot update romhop_gui::shell::Shell while it is already being updated'. Cause: shell.rs ~130 AppEvent::ShowWindow calls crate::show_window(cx) inside Shell::on_event; show_window updates/open_window with the Shell root view. 2) No covers shown in gallery with real services (fakes untested here); root cause unknown. 3) Gallery has Select all but no Unselect all / clear selection.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Tray Show window after close-to-tray reopens/raises the window without panic (defer show_window out of the Shell update, e.g. cx.defer); same for any other re-entrant path
- [x] #2 Gallery shows covers with real services; root cause documented in notes (cover URL/path_cover_small, cache dir, decode, or loader wiring)
- [x] #3 Gallery has Unselect all (or Select all toggles to Clear selection) that clears the cross-platform selection
- [x] #4 cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21: 2ce5491 (defer show_window), 2260be7 (covers: core url() prefixed base to absolute url_cover -> http://rommhttps://...; now external urls fetched as-is w/o token, path_cover_small preferred, first failure logged once), 3969659 (Select all + Clear selection), 05e6e65. HEAD clean-export test 364 pass. Manual re-check pending.

2026-12-21 smoke 4: tray Show OK, Clear selection OK. Covers STILL fail: 'Could not reach RomM: http: invalid uri character'. Cause: RomM path_cover_small carries ?ts=<updated_at> with a space (httpx auto-encodes, ureq rejects). Fix: percent-encode invalid chars in core url building. Dolphin light theme when opened via Open folder = test artifact (child inherits isolated XDG_CONFIG_HOME -> no kdeglobals).

2026-12-21: d3fdf39 core encode_uri in RommClient::url + send_get_external (space, non-ASCII, unsafe chars; keeps %XX / ? & = #). 368 pass. Known edge: a literal '#' or '?' inside a server-provided file path segment (e.g. 'Game #2.zip') is still treated as fragment/query; fix if seen. path_cover_small shape (?ts=<datetime with space>) inferred from error, not verified against RomM source.

2026-12-21: user smoke confirmed tray Show, covers, Clear selection.
<!-- SECTION:NOTES:END -->
