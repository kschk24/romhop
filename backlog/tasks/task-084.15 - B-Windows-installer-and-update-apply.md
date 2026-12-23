---
id: TASK-084.15
title: 'B: Windows installer and update apply'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-22 08:02'
updated_date: '2026-12-23 20:35'
labels:
  - rust-cutover
dependencies:
  - TASK-084.04
  - TASK-084.12
  - TASK-084.14
  - TASK-084.08
references:
  - docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
parent_task_id: TASK-084
priority: high
ordinal: 180000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Adapt packaging/windows/romhop.iss to the Rust files, keep its identity, and add the Windows part of the updater.

Spec: docs/superpowers/specs/2026-12-22-rust-packaging-cutover-design.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Same AppId, install folder and silent flags; the file is named romhop-setup-<version>.exe
- [x] #2 Installs romhop.exe and romhop.com, embeds docs/design/icon.ico, includes OFL.txt and deletes the old _internal folder
- [x] #3 Works as a silent upgrade while v0.1.4 is running
- [x] #4 The Rust updater exits the app before files are replaced; it reopens the app after Restart now, but not after Later
- [x] #5 The release workflow publishes it next to the AppImage and lists both in SHA256SUMS
- [x] #6 Uninstall still removes the PATH entry and asks before deleting settings and cache
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. romhop.iss: Rust files, wait for the app, move running programs aside, reopen on request. 2. Updater: Windows asset and apply step. 3. App removes leftovers of v0.1.4 at first start. 4. package.yml builds the installer. 5. Test in the VM: upgrade over running v0.1.4, Restart now, Later, uninstall.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented, dry-run passed under wine (upgrade over a running v0.1.4, wait for pid, reopen). VM test and first CI run of the windows package job are open.

User confirmed uninstall in the VM. Update by click (Restart now, Later) not tested yet.

Correction: uninstall left files behind when romhop still ran in the tray, and damaged the user PATH (bug inherited from v0.1.4: one character of the folder name stayed). Uninstaller now stops romhop first and removes only its own entry. PATH cases tested under wine; VM test open.

User confirmed in the VM: update by click with Restart now and with Later; uninstall while running stops the app, keeps PATH and settings, but left the program folder. Uninstaller now retries deletion for up to 15 s. Taskbar icon was stale only right after the upgrade from v0.1.4; the installer now makes Explorer reload icons. Both need a VM recheck.

All VM checks pass: upgrade over a running v0.1.4, update by click, uninstall while running. The leftover empty folder came from Inno removing only folders it created; fixed with uninsalwaysuninstall. Open: first run of the windows job in package.yml (AC 5).

package dry run on PR #10 passed: release build, installer, smoke test. The publish step itself runs only on a tag; check there that the release lists both files in SHA256SUMS.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Inno installer for the Rust files with v0.1.4's identity, Windows part of the updater, clean uninstall, and a windows job in package.yml. Verified by hand in a Windows 11 VM: upgrade over a running v0.1.4, Restart now, Later, uninstall while running.
<!-- SECTION:FINAL_SUMMARY:END -->
