---
id: TASK-077.11
title: 'Redesign: settings form, save bar and Tools panel'
status: To Do
assignee: []
created_date: '2026-12-22 02:44'
labels:
  - rust-rewrite
  - rust-gui
  - gui-redesign
dependencies:
  - TASK-077.03
  - TASK-077.04
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
parent_task_id: TASK-077
priority: medium
ordinal: 152000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Groups, labels and help get clearer, actions move to a Tools panel, and saving reports what is wrong and where. FieldSpec.category is the ini section name, so the new groups live in a display table in romhop-ui-model and core stays unchanged.

Spec: docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md §9.1, 9.2, 9.4, 9.5
Mockups: docs/design/screens/settings.svg, docs/design/screens/settings-more.svg, docs/design/screens/settings-end.svg, docs/design/screens/settings-min.svg, docs/design/screens/settings-states.svg
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every setting shows with group, label, help and unit from §9.2; a test checks that every schema key has exactly one display entry
- [ ] #2 An existing settings.ini loads and saves with the same sections and keys as before (test)
- [ ] #3 The save bar shows clean, dirty with count, saving, saved, saved with a problem, invalid value and save failed
- [ ] #4 An invalid value marks its field, scrolls to it and focuses it
- [ ] #5 Discard changes drops edits; switching tabs keeps them
- [ ] #6 Tools runs scan, upload, update check and wizard, and shows scan running and failed
- [ ] #7 Below 1080 px Tools is the last section of the form
- [ ] #8 Search matches label, help and group; without a hit it shows an empty state with Clear search
- [ ] #9 cargo test --workspace and cargo clippy are clean; CHANGELOG Unreleased has an entry
<!-- AC:END -->
