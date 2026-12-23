---
id: TASK-088.11
title: Downloads screen slides out of the footer
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 23:53'
updated_date: '2026-12-23 01:33'
labels:
  - rust-gui
  - downloads-view
dependencies:
  - TASK-088.10
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
parent_task_id: TASK-088
priority: medium
ordinal: 215000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the user's hand test: the Downloads screen belongs to the footer, so it should slide up out of it and back down, and a click on the download part of the footer should open it.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md (4.4, 4.5 Opening and closing)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The Downloads screen slides up out of the footer when it opens and back down when it closes, however it is opened or closed
- [x] #2 A click on the download part of the footer opens the screen, or closes it when open; the buttons there keep their own action
- [x] #3 Opening and closing in quick succession never jumps, and a closing panel takes no clicks
- [x] #4 With reduced motion it changes at once
- [x] #5 The user confirmed it by hand
- [x] #6 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Full run on 5f02cd0: 859 tests passed, 0 failed; clippy, fmt and core rule script clean. Open: check by hand (#5).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent.
<!-- SECTION:FINAL_SUMMARY:END -->
