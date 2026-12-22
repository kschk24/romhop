---
id: TASK-088.09
title: 'Downloads screen: download now and quicker resume'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-22 23:29'
labels:
  - rust-gui
  - downloads-view
dependencies:
  - TASK-088.07
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
parent_task_id: TASK-088
priority: medium
ordinal: 208000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Two wishes from the user's first try of the Downloads screen. Moving a game to the top only makes it next; users also want to start a waiting game at once in place of the current one. After a server outage the queue took up to a minute to go on, which felt broken.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md (3.2, 3.4, 4.1, 4.3, 4.5)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Download now on a waiting row, or Enter on the focused row, starts that game; the current one becomes the first waiting row and later resumes from its partial file
- [ ] #2 A game that is being unpacked finishes first, then the chosen game starts
- [ ] #3 Download now while paused resumes the queue with the chosen game
- [ ] #4 After an outage the queue goes on within about 5 seconds of the server answering again, or 30 seconds when the outage lasted over 5 minutes
- [ ] #5 The user tried both by hand
- [ ] #6 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->
