---
id: TASK-072.18
title: Detect ROMs folder from ES-DE es_settings.xml
status: In Progress
assignee: []
created_date: '2026-12-21 13:00'
updated_date: '2026-12-24 01:07'
labels:
  - rust-rewrite
  - rust-gui
  - core-dedup
  - rust-gui-p3
dependencies: []
references:
  - docs/superpowers/specs/2026-11-30-rust-rewrite-design.md
parent_task_id: TASK-072
priority: low
ordinal: 125000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Smoke 2026-12-21: wizard 'Detect' fills saves/states from retroarch.cfg but never roms_root (Python never did either; RetroArch cfg has no ROMs folder). ES-DE stores it: ~/ES-DE/settings/es_settings.xml <string name="ROMDirectory" value="..."/> (user: /home/user/Games/Emulation). Empty value = ES-DE default ~/ROMs. New feature, core-owned (Service Layer).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 romhop-core esde_cfg::detect_rom_dir reads ROMDirectory from ES-DE settings ( if set, else ~/ES-DE; legacy ~/.emulationstation as fallback); empty value -> ~/ROMs; %ESPATH%/~ expanded; unit tests with temp dirs
- [x] #2 Wizard Detect (and Settings, if it has a detect action) pre-fills roms_root when it is unset; never overwrites a user-set value
- [x] #3 CLI setup uses the same core function for its default roms_root prompt
- [x] #4 cargo test --workspace green; CHANGELOG Unreleased updated
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
AC#3 (CLI setup uses detect_rom_dir) not satisfied: Rust CLI has no setup command; only wizard/settings use it.

2026-12-22 missing: only AC#3. Rust CLI has no setup command yet (TASK-084.19); it should call esde_cfg::detect_rom_dir for the roms_root default.

2026-12-24: AC #3 done on feat/setup-command. romhop setup suggests esde_cfg::detect_rom_dir when no ROMs folder is saved; a saved folder stays the default. 886 workspace tests, clippy, fmt and core rule pass; real binary checked in an isolated Linux home. Not yet merged.
<!-- SECTION:NOTES:END -->
