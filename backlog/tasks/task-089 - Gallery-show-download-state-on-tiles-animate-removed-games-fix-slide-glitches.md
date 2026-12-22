---
id: TASK-089
title: >-
  Gallery: show download state on tiles, animate removed games, fix slide
  glitches
status: To Do
assignee: []
created_date: '2026-12-22 22:58'
labels:
  - rust-gui
  - gallery
  - motion
dependencies:
  - TASK-088.05
references:
  - TASK-075
  - crates/romhop-ui-model/src/vm/motion.rs
  - crates/romhop-ui-model/src/vm/gallery.rs
  - crates/romhop-gui/src/screens/gallery.rs
documentation:
  - docs/superpowers/specs/2026-12-22-rust-gui-redesign-design.md
  - docs/superpowers/specs/2026-12-22-downloads-view-design.md
priority: medium
ordinal: 207000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
While browsing the gallery, users cannot see which games are queued or downloading, and a removed game disappears without any transition. The tile slide from TASK-075 also has three visible glitches, and the removal animation builds on it. Do the parts in this order.

1. Slide glitches (found in a code review on 2026-12-22, not reproduced in the running app)
- GalleryView::step_motion treats every tile of the filtered list as staying, so a tile whose new slot is off screen vanishes instead of fading. Most visible on sort.
- Placed stores the position but not the opacity, and leaving tiles are not recorded. A second change within 300 ms makes half-faded tiles jump to full opacity and leaving tiles vanish. Fast typing in the search box triggers it.
- step_motion reads the scroll offset before GPUI's uniform_list clamps it or scrolls to the cursor. After scrolling far down and filtering to a few games, the first frame draws staying tiles far out of place.

2. Download state on the tile
Shown in the bottom right corner of the cover, where the Downloaded badge is. The data comes from AppEvent::Downloads (DownloadsState: current, waiting, halt, partial); the gallery does not handle that event yet.
- Waiting: Queued badge, static.
- Downloading: percent badge and a 4 px progress bar along the bottom edge of the cover. The bar follows the numbers directly. No pulse or shimmer.
- Size unknown: Downloading badge, no bar.
- Paused or stopped: Paused badge on the front game, the bar stays where it was.
- Finished: the badge changes to Downloaded with a 150 ms fade and the bar goes away.

3. Removed games
Remove deletes the local files; the game stays in RomM.
- Normal view: the tile stays and only its Downloaded badge fades out in 150 ms.
- With Downloaded only on: the tile fades out and the others slide into the gap with the existing 300 ms slide. Today LocalRemoved sets no LayoutChange, so the grid jumps.
- A finished download that adds a tile under Downloaded only appears at once, so the grid does not move on its own while the user browses.

Which state a tile shows is decided in romhop-ui-model; widgets only draw it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A visible tile whose new slot is off screen fades out instead of vanishing
- [ ] #2 A second layout change during a slide continues from the current position and opacity of every tile, leaving tiles included
- [ ] #3 Filtering to a few games after scrolling far down shows no frame with tiles out of place
- [ ] #4 Tiles show Queued, percent with progress bar, Downloading (size unknown), Paused and Downloaded according to the download state
- [ ] #5 A cancelled or failed download, or a game taken out of the queue, leaves no queue badge or bar on its tile
- [ ] #6 Removing a game fades out only its Downloaded badge; with Downloaded only on, its tile fades out and the others slide into the gap
- [ ] #7 A download that finishes while Downloaded only is on adds its tile without moving the grid in an animation
- [ ] #8 With reduced motion every change shows at once and the badge text still tells the state
- [ ] #9 Unit tests in romhop-ui-model cover the tile state for each download state and the interrupted slide
- [ ] #10 The user checked the slides and badges by hand in the running app
- [ ] #11 Redesign spec 4.8 describes the new motion and CHANGELOG.md Unreleased has an entry
- [ ] #12 cargo test --workspace, cargo clippy --workspace --all-targets and scripts/check_core_rule.sh pass
<!-- AC:END -->
