---
id: TASK-088.10
title: 'Downloads screen: visible swap with the current download'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 23:48'
updated_date: '2026-12-23 01:33'
labels:
  - rust-gui
  - downloads-view
dependencies:
  - TASK-088.09
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
parent_task_id: TASK-088
priority: medium
ordinal: 214000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In the user's hand test Download now did not read as a swap: the row moved to the first place and the card changed its text a moment later. The two games should visibly change places, and dropping a game on the current download should do the same.

Spec: docs/superpowers/specs/2026-12-22-downloads-view-design.md (4.3, 4.5 The swap)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Download now by click or Enter moves the chosen game up into the card and the interrupted one down into the first row, in one movement that starts with the click
- [x] #2 Dropping a game on the current download does the same as Download now; the card shows that it accepts the drop
- [x] #3 A switch that does not happen leaves the screen showing the real state
- [x] #4 With reduced motion everything changes at once
- [x] #5 The user confirmed the swap and the drop by hand
- [x] #6 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Download now was merged into Move to top (TASK-088.12); the swap is the same.

Full run on 5f02cd0: 859 tests passed, 0 failed; clippy, fmt and core rule script clean. Open: check by hand of the final version (#5).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent.
<!-- SECTION:FINAL_SUMMARY:END -->
