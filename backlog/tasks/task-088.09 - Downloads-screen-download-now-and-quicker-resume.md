---
id: TASK-088.09
title: 'Downloads screen: download now and quicker resume'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 23:29'
updated_date: '2026-12-23 01:33'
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
- [x] #1 A game that is being unpacked finishes first, then the chosen game starts
- [x] #2 After an outage the queue goes on within about 5 seconds of the server answering again, or 30 seconds when the outage lasted over 5 minutes
- [x] #3 The user tried both by hand
- [x] #4 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
- [x] #5 Move to top on a waiting game puts it in place of the current download at once; the interrupted game becomes the first waiting row and later resumes from its partial file
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
The user dropped the separate Download now button after trying it: Move to top does this now (TASK-088.12).

Full run on 5f02cd0: 859 tests passed, 0 failed; clippy, fmt and core rule script clean. Open: check by hand (#3).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
2026-12-23: closed on the user's word that the hand test is done; not observed by the agent.
<!-- SECTION:FINAL_SUMMARY:END -->
