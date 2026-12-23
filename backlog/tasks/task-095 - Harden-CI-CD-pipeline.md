---
id: TASK-095
title: Harden CI/CD pipeline
status: Done
assignee: []
created_date: '2026-12-23 02:04'
updated_date: '2026-12-23 02:39'
labels: []
dependencies: []
ordinal: 217000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Outcome: no untested code can be released, third-party build inputs are pinned, and CI wastes no runs or cache. From the CI/CD review of 2026-12-23.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 package.yml builds only after the rust workflow passed
- [x] #2 Actions pinned by commit hash and current; appimagetool and AppImage runtime pinned with sha256
- [x] #3 Push CI only on main; PRs always run; cache saved only from main
- [x] #4 Every job has a timeout; cargo uses --locked; Rust version pinned in rust-toolchain.toml
- [x] #5 Provenance attested before publishing; dependabot keeps actions and toolchain current
- [x] #6 Manual package run on the branch passes
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
One branch ci/harden-pipeline, edit workflows, build_appimage.sh, rust-toolchain.toml, dependabot.yml, release skill.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch ci/harden-pipeline. Verified locally: actionlint, cargo metadata --locked, appimagetool 1.9.1 with pinned runtime on a dummy AppDir. Open: AC 1 and 6 need a push (gh workflow run package.yml --ref ci/harden-pipeline). Main ruleset is set up by the user.

Dry run 51227982445 passed: test jobs ran before the build, upgrade test from v0.1.4 green with the pinned runtime. PR #7 checks green. Release job (attest, publish) runs first on the next tag.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
package.yml gated on rust.yml, build inputs pinned, push CI on main only, CONTRIBUTING.md added.
<!-- SECTION:FINAL_SUMMARY:END -->
