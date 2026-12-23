---
id: TASK-088.12
title: 'Downloads screen: progress of waiting games, order while paused'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-23 00:32'
updated_date: '2026-12-23 01:33'
labels:
  - rust-gui
  - downloads-view
dependencies:
  - TASK-088.11
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
parent_task_id: TASK-088
priority: medium
ordinal: 216000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the user's hand test: a waiting game that is partly downloaded only shows its total size, and putting another game on the card while the queue is paused resumed the download.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md (3.2, 4.1, 4.3, 4.5)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A waiting game with a partial download shows both amounts, like 24.2/46.0 MB, also after a restart
- [x] #2 Changing the order while paused, by button, key or drop on the card, never resumes the queue
- [x] #3 The remaining size in the header leaves out what is already there
- [x] #4 The speed graph stays visible while two games change places
- [x] #5 The user confirmed it by hand
- [x] #6 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
- [x] #7 There is one button, Move to top, which puts a game in place of the current download; Download now is gone
- [x] #8 A dragged row stays in line with the list and moves only up and down
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Full run on 5f02cd0: 859 tests passed, 0 failed; clippy, fmt and core rule script clean. Open: check by hand (#5).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent.
<!-- SECTION:FINAL_SUMMARY:END -->
