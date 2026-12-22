---
id: TASK-072.31
title: 'Rust CLI: full Python parity for frog help'
status: Done
assignee: []
created_date: '2026-12-22 01:03'
updated_date: '2026-12-22 01:11'
labels:
  - rust-gui-p3
dependencies:
  - TASK-072.30
references:
  - docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
parent_task_id: TASK-072
ordinal: 138000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-070 shipped frog only on top-level --help with plain clap body. Match Python _format_help_with_frog: frog on subcommand help too, re-wrapped and coloured body. Spec: docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Frog drawn on top-level and subcommand --help on a TTY, not when piped
- [x] #2 Body re-wrapped to terminal width and coloured like Python
- [x] #3 Tests cover TTY and non-TTY output; fmt, clippy -D warnings, tests green
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
frog.rs: usage band, art gutter, clap body re-rendered at body width (wrap_help feature), dim rounded panels, bold-cyan command names, Arguments/Options/Commands order. Differs from typer: option rows keep clap column layout (no separate short-switch column). Terminal width: COLUMNS, then TIOCGWINSZ (libc), else 80.
<!-- SECTION:NOTES:END -->
