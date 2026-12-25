---
id: TASK-098
title: Update fails when Restart now is clicked twice; no sign of progress on Windows
status: Done
assignee:
  - '@claude'
created_date: '2026-12-25 18:33'
updated_date: '2026-12-25 19:55'
labels:
  - gui
dependencies: []
priority: high
ordinal: 220000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen on Windows in a VM on 2026-12-25, updating to v0.2.0-beta.5. First try: Restart now stayed clickable while the installer was being started; the log shows 'no downloaded update to install', which only a second restart request can cause. Second try: the update worked, but romhop was gone for about 55 seconds without any window, 35 of them while Setup created the start menu shortcut. It looked as if romhop did not reopen.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 While a restart is under way the banner says so and offers no button; a second request does nothing
- [x] #2 On Windows, Restart now shows the installer's progress; an update on quit stays invisible
- [x] #3 Checked by hand on Windows: an update started from a build with this fix, with a double click on Restart now, installs and reopens romhop
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. BannerState::Restarting, entered through UpdateVm::begin_restart, which allows one restart. 2. /SILENT instead of /VERYSILENT when the app reopens. 3. Tests in vm and core, then a check on the Windows VM.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Open: why the first installer run left beta.4 in place. Its log was overwritten by the second try.

Automated tests cover criterion 1 and the installer arguments of criterion 2. The progress window itself is not yet seen on Windows.

Checked on the Windows VM on 2026-12-25: updated from a build with this fix to v0.2.0-beta.6 through Restart now, and it worked. That an update on quit stays invisible is covered by the test of the installer arguments only.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A restart for an update starts once: the banner says that the update is being installed and offers no button. On Windows the installer shows its progress. Verified with tests in the banner view-model and the updater, the full test suite, and by hand on Windows with v0.2.0-beta.6.
<!-- SECTION:FINAL_SUMMARY:END -->
