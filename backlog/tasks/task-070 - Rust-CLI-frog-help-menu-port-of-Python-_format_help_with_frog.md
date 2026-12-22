---
id: TASK-070
title: 'Rust CLI: frog help menu (port of Python _format_help_with_frog)'
status: Done
assignee: []
created_date: '2026-12-20 19:42'
updated_date: '2026-12-22 01:25'
labels:
  - rust-rewrite
  - rust-gui-p3
dependencies: []
priority: low
ordinal: 91000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Python's top-level --help draws FROG art (src/romhop/_frog.py) in a left gutter beside typer's help body, via _format_help_with_frog in src/romhop/cli.py, only when stdout is an interactive terminal (_show_frog). The Rust CLI (clap) has plain help. Port it. Design spec: docs/superpowers/specs/2026-11-30-rust-rewrite-design.md. Not in the first slice (config/login/download/scan).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 romhop --help on a TTY shows the frog art in a left gutter beside the clap help body
- [x] #2 Piped or redirected output (and NO_COLOR/non-TTY) prints plain clap help with no art
- [x] #3 Art text is shared with or copied from src/romhop/_frog.py, not redrawn
- [x] #4 Subcommand --help stays plain unless Python also draws the frog there
<!-- AC:END -->
