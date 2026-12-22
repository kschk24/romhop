---
id: TASK-088.03
title: 'Downloads core: queue file version 2'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-22 21:16'
updated_date: '2026-12-22 21:35'
labels:
  - rust-gui
  - downloads-view
dependencies: []
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
  - docs/superpowers/plans/2026-12-22-downloads-view.md
parent_task_id: TASK-088
priority: high
ordinal: 201000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The saved queue holds only ids and names, so platform, size and cover are missing after a restart, and a game id could be used against another server. Plan task 3, spec 5.3.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md
Plan: docs/superpowers/plans/2026-12-22-downloads-view.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Full game data, server address, paused flag and update version survive a restart
- [ ] #2 The v0.2.0-beta.1 and beta.2 format is converted, with details from the library cache; games not in it are marked for lookup
- [ ] #3 One unreadable item does not drop the others; a missing or corrupt file is an empty queue
- [ ] #4 The file is written atomically
- [ ] #5 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->
