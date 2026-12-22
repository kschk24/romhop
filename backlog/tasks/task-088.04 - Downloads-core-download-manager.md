---
id: TASK-088.04
title: 'Downloads core: download manager'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-22 21:41'
labels:
  - rust-gui
  - downloads-view
dependencies:
  - TASK-088.02
  - TASK-088.03
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
  - docs/superpowers/plans/2026-12-22-downloads-view.md
parent_task_id: TASK-088
priority: high
ordinal: 202000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
One core object owns queue, order, pause, stop reasons, finished list and speed history, so no frontend decides anything about the queue. run(cancel) blocks and the core starts no thread. Plan task 4, spec 3.2 to 3.7 and 5.1.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md
Plan: docs/superpowers/plans/2026-12-22-downloads-view.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Moving, adding and removing entries during a download changes what runs next and never interrupts the running game
- [ ] #2 Pause survives a restart, and neither adding games nor a returning server undoes it
- [ ] #3 An unreachable server, rejected token, bad ROMs folder or full disk stops the queue and keeps every game; an unreachable server is pinged every 60 seconds and the queue then goes on by itself
- [ ] #4 A 404, or a 500 with a working ping, fails that game only
- [ ] #5 Games queued from another RomM address are not fetched before the user accepts
- [ ] #6 The update entry can be moved and removed, and the games below it continue when the install fails
- [ ] #7 Speed, average, peak and time left follow spec 3.7, tested with an injected clock, and drop to zero when the connection hangs
- [ ] #8 Adding 500 games saves the queue once; an unwritable queue file does not block commands
- [ ] #9 CONTEXT.md describes the new terms
- [ ] #10 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->
