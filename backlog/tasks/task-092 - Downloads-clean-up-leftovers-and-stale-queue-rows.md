---
id: TASK-092
title: 'Downloads: clean up leftovers and stale queue rows'
status: To Do
assignee: []
created_date: '2026-12-22 23:30'
labels:
  - rust-gui
  - downloads-followup
dependencies:
  - TASK-088
documentation:
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
priority: low
ordinal: 211000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the final review of TASK-088: partial files of failed games stay on disk once their row is cleared or lost at a restart; resuming after a power loss trusts the length of the partial file, though its end may never have reached the disk; the queue still says it will install a version that was installed by hand meanwhile.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Partial files that belong to no queued or failed game are removed
- [ ] #2 Resuming loads the last few MB again
- [ ] #3 An update row for the installed or an older version disappears at startup
<!-- AC:END -->
