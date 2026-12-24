---
id: TASK-057
title: First-class Upload front door (standalone command + GUI dialog)
status: Done
assignee: []
created_date: '2026-06-25 17:34'
updated_date: '2026-12-23 21:33'
labels:
  - upload-frontdoor
dependencies: []
documentation:
  - docs/superpowers/specs/2026-06-25-upload-front-door-design.md
ordinal: 75000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Make Upload-to-RomM a first-class action in both frontends instead of being reachable only through scan. Standalone CLI `upload` command (variadic names like download, --platform filter, --yes) and a standalone GUI Upload dialog, both running the match internally to discover Unmatched games (discovery only — scan keeps cache seeding). Full parity with the scan-path (create-missing-platform, unresolvable shown disabled). See design spec for grilled decisions.
<!-- SECTION:DESCRIPTION:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
All 4 subtasks complete: core seam (057.01), CLI upload command (057.02), GUI Upload dialog + Settings button (057.03), README + CHANGELOG docs (057.04).
<!-- SECTION:FINAL_SUMMARY:END -->
