---
id: TASK-063
title: GUI Upload Dialog platform filter doesnt work fully
status: Done
assignee: []
created_date: '2026-06-25 18:12'
updated_date: '2026-06-25 20:29'
labels:
  - bug
dependencies: []
priority: high
ordinal: 84000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When i filter for "retroarchCores" platform it only shows retroarchCores, but if i select "ps2" the selection doesnt change
<!-- SECTION:DESCRIPTION:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Root cause: _refresh_rows used QLayout.takeAt to rebuild the filtered list, but takeAt only detaches the layout item — the container widget stays parented to the scroll area and keeps painting, so filtered-out rows lingered (filter looked broken). Fix: hide() each container removed from the layout and show() each one re-added. Added test_platform_filter_hides_filtered_out_rows asserting isHidden() state across filter switches.
<!-- SECTION:NOTES:END -->
