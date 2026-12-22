---
id: TASK-069
title: >-
  Bug: covers fetched from external url_cover instead of RomM-hosted
  path_cover_small
status: To Do
assignee: []
created_date: '2026-11-29 20:18'
updated_date: '2026-12-22 11:04'
labels:
  - bug
  - gui
dependencies: []
ordinal: 90000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
romm_client.Rom only maps url_cover, and gui/covers.py downloads that. url_cover is the original metadata source URL (IGDB t_1080p, or ScreenScraper mediaJeu.php). ScreenScraper links answer HTTP 200 with body 'Erreur de login', so tiles stay blank (e.g. rom 59/61 'Dragon Ball' GBA 2-in-1s) although the RomM web UI shows covers. RomM's /api/roms list already returns path_cover_small / path_cover_large (server-relative /assets/romm/resources/... with a ?ts= query containing a raw space). Found during TASK-068 GPUI spike.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Rom carries path_cover_small (and large if needed); cover loading prefers path_cover_small, falls back to url_cover
- [ ] #2 Query string with spaces (?ts=YYYY-MM-DD HH:MM:SS) is requested correctly
- [ ] #3 Non-image response bodies are treated as a missing cover, not a blank tile
- [ ] #4 Tests cover the preference order and the non-image body case
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-22 status: Rust prefers path_cover_small (romm_client.rs) and encodes spaces in ?ts= (tested): AC#1, AC#2 covered. Missing: AC#3, cover_cache.rs writes any response body to <id>.img, so a non-image body (e.g. 'Erreur de login' from the url_cover fallback) shows as missing and is never refetched. AC#4, no test found for the preference order or the non-image body. Python GUI still unfixed (removed by TASK-084.21).
<!-- SECTION:NOTES:END -->
