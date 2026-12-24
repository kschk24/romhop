---
id: TASK-097
title: Offer the setup wizard when the saved connection does not work
status: To Do
assignee: []
created_date: '2026-12-23 20:39'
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
- [ ] #1 With a saved URL and token but an unreachable or rejecting server, the library error offers 'Run setup wizard' next to 'Try again'
- [ ] #2 The error text says in plain words that the address or token may be wrong, without raw text such as 'os error 11001'
- [ ] #3 One failed connection at startup shows one message, not three toasts
- [ ] #4 A start without any settings still opens the wizard, checked once on Windows after deleting settings and token
<!-- AC:END -->
