---
id: TASK-097
title: Offer the setup wizard when the saved connection does not work
status: Done
assignee:
  - '@claude'
created_date: '2026-12-23 20:39'
updated_date: '2026-12-25 17:23'
labels:
  - gui
dependencies: []
references:
  - crates/romhop-ui-model/src/vm/wizard.rs
  - crates/romhop-ui-model/src/vm/gallery.rs
priority: medium
ordinal: 219000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen on Windows in a VM on 2026-12-23: the app opened to 'Library not loaded' with three error toasts and no hint that setup is needed. The wizard opens at startup only when the RomM URL or token is missing (should_auto_launch in crates/romhop-ui-model/src/vm/wizard.rs). Here a URL (left from testing) and a token were saved, but the server did not exist, so the user got 'Try again' and 'Open Settings' only. A user who reinstalls or whose server moved ends up in the same place. An unreachable server can also be a short outage, so the wizard must not open by itself on every failed load.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 With a saved URL and token but an unreachable or rejecting server, the library error offers 'Run setup wizard' next to 'Try again'
- [x] #2 The error text says in plain words that the address or token may be wrong, without raw text such as 'os error 11001'
- [x] #3 One failed connection at startup shows one message, not three toasts
- [x] #4 A start without any settings still opens the wizard, checked once on Windows after deleting settings and token
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Error state of the library: buttons Try again, Run setup wizard, Open Settings; first button is the primary one.
2. failure::library: plain wording for an unreachable server, a rejected token and an answer that is not from RomM.
3. ToastVm: one toast (and desktop notification) per outage, reset when the lamp reports RomM as connected. A failed cover goes to the activity log only.
4. Tests in vm and shell. Check a start without settings on the Windows VM.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Library load, connection lamp and the first failed cover each raised their own error toast; Try again added more. Now one toast per outage, until the lamp reports RomM as connected. Failed covers only go to the activity log.
Tests: crates/romhop-gui/tests/outage.rs, vm toast, gallery and failure tests. fmt, clippy, full test suite and core rule pass.
Open: criterion 4, by hand on the Windows VM. The rule that opens the wizard did not change.

Criterion 4 checked by hand on the Windows VM on 2026-12-25 with the installer built from this branch: no settings folder, no stored token, the wizard opened by itself.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
One failed connection now shows one message in plain words, and the library error offers the setup wizard next to Try again. A start without settings still opens the wizard. Verified with the outage, toast, gallery and failure tests, the full test suite, and by hand on Windows.
<!-- SECTION:FINAL_SUMMARY:END -->
