---
id: TASK-072.29
title: 'Lamp visibility from real window events, drop 1 Hz repaint tick'
status: Done
assignee: []
created_date: '2026-12-22 01:03'
updated_date: '2026-12-22 01:07'
labels:
  - rust-gui-p3
dependencies:
  - TASK-072.28
references:
  - docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
parent_task_id: TASK-072
ordinal: 136000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Lamp counts window hidden after 2.5 s without paint and runs a 1 s cx.notify tick. Drive hidden/visible from window show/hide and tray events instead (small hook in shell). Spec: docs/superpowers/handoffs/2026-12-21-rust-gui-p3.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Polling pauses on hide-to-tray and one re-check runs on show, from real events
- [x] #2 No periodic repaint tick remains in screens/connection.rs
- [x] #3 VM-level test for pause/resume; fmt, clippy -D warnings, tests green
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
AppEvent::WindowVisible emitted from lib.rs (show_window, on_window_closed, hidden start); vm::connection::PollGate holds pause/resume logic (tested); poll timer wakes every POLL_INTERVAL, no cx.notify tick. Real-window behaviour not manually smoked.
<!-- SECTION:NOTES:END -->
