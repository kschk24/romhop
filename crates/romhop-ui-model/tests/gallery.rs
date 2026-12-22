//! Gallery VM, ported from Python tests/test_gui_views.py + test_gui_filter_bar.py.
use romhop_ui_model::Rom;
use romhop_ui_model::vm::busy::BusyState;
use romhop_ui_model::vm::gallery::{
    FilterLayout, GAP, GalleryFilter, GalleryPanel, GalleryVm, PAD, SortOrder, StateAction, TILE_W, columns_for_width,
    count_text, filters_label, menu_values_label, platform_options, rows_for, values_label,
};

fn rom(id: i64, name: &str, slug: &str) -> Rom {
    Rom {
        id,
        name: name.into(),
        platform_slug: slug.into(),
        ..Default::default()
    }
}

fn names(vm: &GalleryVm) -> Vec<String> {
    vm.visible().into_iter().map(|t| t.rom.name).collect()
}

fn selected(vm: &GalleryVm) -> Vec<String> {
    vm.selected_roms().into_iter().map(|r| r.name).collect()
}

/// A..=last on one platform, ids 1.., all visible.
fn letters(last: char) -> GalleryVm {
    let mut vm = GalleryVm::new();
    vm.set_roms(
        ('A'..=last)
            .enumerate()
            .map(|(i, c)| rom(i as i64 + 1, &c.to_string(), "nes"))
            .collect(),
        [],
    );
    vm
}

#[test]
fn platforms_are_unique_sorted_with_counts() {
    let mut vm = GalleryVm::new();
    vm.set_roms(vec![rom(1, "A", "snes"), rom(2, "B", "nes"), rom(3, "C", "snes")], []);
    assert_eq!(vm.platforms(), vec![("nes".into(), 1), ("snes".into(), 2)]);
}

#[test]
fn filter_rules_combine() {
    let mut vm = GalleryVm::new();
    let mut sonic = rom(1, "Sonic", "genesis");
    sonic.regions = vec!["USA".into()];
    let mut rage = rom(2, "Streets of Rage", "genesis");
    rage.languages = vec!["Japanese".into()];
    vm.set_roms(vec![sonic, rage, rom(3, "Mario", "nes")], [1]);
    assert_eq!(
        names(&vm),
        ["Mario", "Sonic", "Streets of Rage"],
        "default sort Name A-Z, no filter"
    );

    vm.set_filter(GalleryFilter {
        platform: Some("genesis".into()),
        ..Default::default()
    });
    assert_eq!(names(&vm), ["Sonic", "Streets of Rage"]);
    vm.set_filter(GalleryFilter {
        platform: Some("genesis".into()),
        search: " SO ".into(),
        ..Default::default()
    });
    assert_eq!(
        names(&vm),
        ["Sonic"],
        "query is trimmed, case-insensitive, combines with platform"
    );
    vm.set_filter(GalleryFilter {
        downloaded_only: true,
        ..Default::default()
    });
    assert_eq!(names(&vm), ["Sonic"]);
    vm.set_filter(GalleryFilter {
        regions: vec!["USA".into(), "Europe".into()],
        ..Default::default()
    });
    assert_eq!(names(&vm), ["Sonic"], "any of the wanted regions");
    vm.set_filter(GalleryFilter {
        languages: vec!["Japanese".into()],
        ..Default::default()
    });
    assert_eq!(names(&vm), ["Streets of Rage"]);
    assert_eq!(vm.visible_count(), 1);
}

#[test]
fn selection_survives_filter_and_spans_platforms() {
    let mut vm = GalleryVm::new();
    vm.set_roms(vec![rom(1, "Sonic", "genesis"), rom(2, "Mario", "nes")], []);
    vm.set_filter(GalleryFilter {
        platform: Some("genesis".into()),
        ..Default::default()
    });
    assert!(vm.toggle(1));
    vm.set_filter(GalleryFilter {
        platform: Some("nes".into()),
        ..Default::default()
    });
    assert!(vm.toggle(2));
    assert_eq!(selected(&vm), ["Sonic", "Mario"], "hidden tiles stay selected");
    assert_eq!(vm.selection_count(), 2);
    assert!(vm.visible()[0].selected);
    assert!(!vm.toggle(1), "unchecking removes from global selection");
    assert_eq!(selected(&vm), ["Mario"]);
    assert!(!vm.toggle(99), "unknown id never selected");
    vm.clear_selection();
    assert_eq!(vm.selection_count(), 0);
}

#[test]
fn a_refreshed_library_keeps_the_selection_of_games_still_there() {
    let mut vm = GalleryVm::new();
    vm.set_roms(vec![rom(1, "Sonic", "genesis"), rom(2, "Mario", "nes")], []);
    vm.toggle(1);
    vm.toggle(2);
    vm.set_roms(vec![rom(2, "Mario", "nes"), rom(3, "Zelda", "nes")], []);
    assert_eq!(vm.selected_roms().iter().map(|r| r.id).collect::<Vec<_>>(), [2]);
    assert_eq!(vm.selection_count(), 1);
}

#[test]
fn set_roms_drops_vanished_selection_and_stale_downloaded() {
    let mut vm = GalleryVm::new();
    vm.set_roms(vec![rom(1, "Sonic", "genesis")], [1]);
    vm.toggle(1);
    assert!(vm.visible()[0].downloaded);
    vm.set_roms(vec![rom(2, "Mario", "nes")], []);
    assert_eq!(vm.selection_count(), 0);
    assert!(!vm.is_downloaded(1));
    assert!(!vm.visible()[0].downloaded);
}

#[test]
fn ribbon_only_on_downloaded_and_mark_downloaded_adds_it() {
    let mut vm = GalleryVm::new();
    vm.set_roms(vec![rom(1, "Sonic", "genesis"), rom(2, "Mario", "nes")], [1]);
    vm.set_sort(SortOrder::NameDesc); // Sonic first
    let ribbons: Vec<bool> = vm.visible().iter().map(|t| t.downloaded).collect();
    assert_eq!(ribbons, [true, false]);
    assert_eq!(vm.visible()[1].platform_slug, "nes", "pill carries the slug");
    vm.mark_downloaded(2);
    assert!(vm.visible()[1].downloaded);
}

#[test]
fn mark_removed_drops_ribbon_and_downloaded_only_entry() {
    let mut vm = GalleryVm::new();
    vm.set_roms(vec![rom(1, "Sonic", "genesis"), rom(2, "Mario", "nes")], [1, 2]);
    vm.mark_removed(&[1]);
    assert!(!vm.is_downloaded(1) && vm.is_downloaded(2));
    let ribbons: Vec<bool> = vm.visible().iter().map(|t| t.downloaded).collect();
    assert_eq!(ribbons.iter().filter(|d| **d).count(), 1);
}

#[test]
fn shift_click_ranges() {
    // Forward and reversed range.
    for (anchor, target) in [(1, 5), (5, 1)] {
        let mut vm = letters('E');
        vm.click(anchor, false);
        vm.click(target, true);
        assert_eq!(selected(&vm), ["A", "B", "C", "D", "E"]);
    }
    // No shift = single toggle.
    let mut vm = letters('C');
    vm.click(1, false);
    vm.click(3, false);
    assert_eq!(selected(&vm), ["A", "C"]);
    // Shift-uncheck clears the range.
    let mut vm = letters('C');
    for id in 1..=3 {
        vm.click(id, false);
    }
    vm.click(1, false);
    vm.click(3, true);
    assert!(selected(&vm).is_empty());
    // Anchor stays fixed during one hold: the second shift-click (C, now selected -> unselect)
    // ranges from A, not from E.
    let mut vm = letters('E');
    vm.click(1, false);
    vm.click(5, true);
    vm.click(3, true);
    assert_eq!(selected(&vm), ["D", "E"]);
}

#[test]
fn shift_range_only_spans_visible_tiles() {
    let mut vm = GalleryVm::new();
    vm.set_roms(
        vec![
            rom(1, "Aa", "nes"),
            rom(2, "Zz", "nes"),
            rom(3, "Ab", "nes"),
            rom(4, "Ac", "nes"),
        ],
        [],
    );
    vm.set_filter(GalleryFilter {
        search: "A".into(),
        ..Default::default()
    });
    vm.click(1, false);
    vm.click(4, true);
    assert_eq!(selected(&vm), ["Aa", "Ab", "Ac"]);
}

#[test]
fn shift_release_starts_new_range_with_gap() {
    let mut vm = letters('G');
    vm.click(1, false);
    vm.click(3, true);
    assert_eq!(selected(&vm), ["A", "B", "C"]);
    vm.shift_released();
    vm.click(5, true);
    assert_eq!(
        selected(&vm),
        ["A", "B", "C", "E"],
        "first shift-click after release re-anchors"
    );
    vm.click(7, true);
    assert_eq!(selected(&vm), ["A", "B", "C", "E", "F", "G"], "D stays a gap");
}

#[test]
fn columns_scale_and_floor_at_one() {
    assert_eq!(columns_for_width(0.), 1);
    assert_eq!(columns_for_width(-50.), 1);
    assert_eq!(columns_for_width(f32::NAN), 1);
    assert_eq!(columns_for_width(TILE_W + 2. * PAD), 1);
    assert_eq!(columns_for_width(1000.), 6);
    assert!(columns_for_width(2000.) > columns_for_width(1000.));
    assert_eq!(
        rows_for(10_001, 6),
        1667,
        "10k+ tiles = rows, only visible rows get built"
    );
    assert_eq!(rows_for(0, 0), 0);
}

#[test]
fn select_visible_and_clear_selection_span_platforms() {
    let mut vm = GalleryVm::new();
    vm.set_roms(vec![rom(1, "A", "nes"), rom(2, "B", "nes"), rom(3, "C", "snes")], []);
    vm.set_filter(GalleryFilter {
        platform: Some("nes".into()),
        ..Default::default()
    });
    assert!(!vm.all_visible_selected());
    vm.select_visible();
    assert!(vm.all_visible_selected());
    assert_eq!(selected(&vm), ["A", "B"]);
    // Select on another platform: selection is global, then one clear drops all of it.
    vm.set_filter(GalleryFilter {
        platform: Some("snes".into()),
        ..Default::default()
    });
    assert!(!vm.all_visible_selected());
    vm.select_visible();
    assert_eq!(vm.selection_count(), 3);
    vm.clear_selection();
    assert_eq!(vm.selection_count(), 0);
    assert!(!vm.all_visible_selected());
    // A fresh shift-click range must not reuse a stale anchor.
    vm.click(1, false);
    assert_eq!(selected(&vm), ["A"]);
}

#[test]
fn sort_orders_put_unknown_last_and_drive_ranges() {
    let mk = |id, name: &str, created: Option<&str>, size, year| Rom {
        created_at: created.map(Into::into),
        fs_size_bytes: size,
        release_year: year,
        ..rom(id, name, "nes")
    };
    let mut vm = GalleryVm::new();
    vm.set_roms(
        vec![
            mk(1, "b", Some("2024-01-01T00:00:00Z"), Some(10), Some(1990)),
            mk(2, "A", None, None, None),
            mk(3, "c", Some("2025-01-01T00:00:00Z"), Some(500), Some(2001)),
        ],
        [],
    );
    let order = |vm: &GalleryVm| names(vm).join("");
    assert_eq!(vm.sort(), SortOrder::NameAsc);
    assert_eq!(order(&vm), "Abc", "case-insensitive");
    vm.set_sort(SortOrder::NameDesc);
    assert_eq!(order(&vm), "cbA");
    vm.set_sort(SortOrder::RecentlyAdded);
    assert_eq!(order(&vm), "cbA");
    vm.set_sort(SortOrder::FileSize);
    assert_eq!(order(&vm), "cbA");
    vm.set_sort(SortOrder::ReleaseYear);
    assert_eq!(order(&vm), "cbA");
    vm.set_sort(SortOrder::FileSize);
    vm.click(3, false);
    vm.click(2, true); // range follows displayed order: c, b, A
    assert_eq!(selected(&vm), ["b", "A", "c"], "all three in the displayed range");
}

#[test]
fn available_filter_values_are_distinct_and_sorted() {
    let mut vm = GalleryVm::new();
    let mut a = rom(1, "A", "nes");
    a.regions = vec!["USA".into(), "Europe".into()];
    let mut b = rom(2, "B", "nes");
    b.regions = vec!["USA".into()];
    b.languages = vec!["English".into()];
    vm.set_roms(vec![a, b], []);
    assert_eq!(vm.available_regions(), ["Europe", "USA"]);
    assert_eq!(vm.available_languages(), ["English"]);
}

#[test]
fn filter_layout_follows_the_inner_width_and_the_menu_counts_what_it_holds() {
    use FilterLayout::{Full, Mid, Narrow};
    for (inner, want) in [(720., Full), (719., Mid), (480., Mid), (479., Narrow)] {
        assert_eq!(FilterLayout::for_inner_width(inner), want, "{inner}");
    }
    assert_eq!(FilterLayout::for_window(1280., true), Full);
    assert_eq!(FilterLayout::for_window(820., true), Narrow);
    let f = GalleryFilter {
        search: "x".into(),
        platform: Some("snes".into()),
        regions: vec!["Europe".into(), "USA".into()],
        languages: vec![],
        downloaded_only: true,
    };
    assert_eq!([Full, Mid, Narrow].map(|l| l.menu_active(&f)), [0, 2, 3]);
    assert_eq!([filters_label(0), filters_label(2)], ["Filters", "Filters (2)"]);
    assert_eq!(values_label("Regions", &[]), "Regions");
    assert_eq!(values_label("Regions", &f.regions), "Regions (2)");
    assert_eq!(menu_values_label(&[]), "All");
    assert_eq!(menu_values_label(&f.regions[..1]), "Europe");
    assert_eq!(menu_values_label(&f.regions), "2 selected");
    assert_eq!(SortOrder::NameAsc.control_label(false), "Sort: Name A–Z");
    assert_eq!(SortOrder::NameDesc.control_label(true), "Name Z–A");
}

#[test]
fn count_line_and_platform_rows() {
    assert_eq!(count_text(412, 412, 0, false), "412 games");
    assert_eq!(count_text(1, 1, 0, true), "1 game");
    assert_eq!(count_text(412, 38, 0, true), "38 of 412 games");
    assert_eq!(count_text(412, 38, 3, false), "38 of 412 games · 3 selected");
    assert_eq!(count_text(412, 412, 3, false), "412 games · 3 selected");
    assert_eq!(count_text(412, 38, 3, true), "3 selected");
    let rows = platform_options(vec![("gba".into(), 2), ("snes".into(), 3)], |s| {
        if s == "snes" { "Arcade".into() } else { s.into() }
    });
    assert_eq!(
        rows,
        [
            (None, "All platforms".into(), 5),
            (Some("snes".into()), "Arcade".into(), 3),
            (Some("gba".into()), "gba".into(), 2),
        ],
        "sorted by display name, not slug"
    );
}

#[test]
fn clear_filters_resets_search_and_every_filter_but_not_sort_or_selection() {
    let mut vm = letters('C');
    let mut a = rom(1, "A", "nes");
    a.regions = vec!["USA".into()];
    vm.set_roms(vec![a.clone(), Rom { id: 2, ..a }], []);
    assert_eq!(vm.region_counts(), [("USA".to_string(), 2)]);
    vm.toggle(1);
    vm.set_sort(SortOrder::NameDesc);
    vm.set_filter(GalleryFilter {
        search: "zz".into(),
        platform: Some("nes".into()),
        downloaded_only: true,
        regions: vec!["USA".into()],
        languages: vec!["x".into()],
    });
    assert_eq!((vm.visible_count(), vm.total()), (0, 2));
    vm.clear_filters();
    assert_eq!(vm.filter(), &GalleryFilter::default());
    assert_eq!((vm.visible_count(), vm.selection_count()), (2, 1));
    assert_eq!(vm.sort(), SortOrder::NameDesc);
}

#[test]
fn each_state_has_its_own_copy_and_buttons() {
    use StateAction::*;
    let select = |busy: BusyState, total, visible| GalleryPanel::select(&busy, total, visible);
    assert_eq!(select(BusyState::Loading, 0, 0), GalleryPanel::Blank);
    assert_eq!(select(BusyState::Scanning, 0, 0), GalleryPanel::Blank);
    assert_eq!(
        select(BusyState::Scanning, 3, 3),
        GalleryPanel::Grid,
        "tiles stay usable"
    );
    assert_eq!(select(BusyState::Loaded, 3, 3), GalleryPanel::Grid);

    let mut filter = GalleryFilter::default();
    let message = |p: &GalleryPanel, f: &GalleryFilter, platform| {
        let m = p.message(f, platform).unwrap();
        (m.title, m.body, m.actions, p.shows_filters())
    };
    let failed = select(BusyState::Error("Could not reach romm.local.".into()), 0, 0);
    assert_eq!(
        [
            select(BusyState::NotConfigured, 0, 0),
            failed,
            select(BusyState::Loaded, 0, 0),
        ]
        .map(|p| message(&p, &filter, None)),
        [
            (
                "Not connected to RomM yet",
                "Set up the connection to see your games here.".to_string(),
                [RunWizard, OpenSettings].as_slice(),
                false
            ),
            (
                "Library not loaded",
                "Could not reach romm.local. Check the connection, then try again.".to_string(),
                [TryAgain, OpenSettings].as_slice(),
                false
            ),
            (
                "No games in RomM yet",
                "Upload local games, or add some in RomM and scan it there.".to_string(),
                [UploadLocal].as_slice(),
                false
            ),
        ]
    );
    let none = select(BusyState::Loaded, 3, 0);
    assert_eq!(
        message(&none, &filter, None),
        (
            "No games match",
            "No game fits these filters.".to_string(),
            [ClearFilters].as_slice(),
            true
        )
    );
    assert_eq!(message(&none, &filter, Some("SNES")).1, "Nothing found in SNES.");
    filter.search = " zelda ".into();
    assert_eq!(message(&none, &filter, None).1, "Nothing found for “zelda”.");
    assert_eq!(
        message(&none, &filter, Some("SNES")).1,
        "Nothing found for “zelda” in SNES."
    );
    assert!(GalleryPanel::Grid.message(&filter, None).is_none());
}

#[test]
fn tiles_fill_the_row_at_every_width() {
    use romhop_ui_model::vm::gallery::{LABEL_H, grid};
    use romhop_ui_model::vm::layout::main_width;
    for open in [false, true] {
        for w in (820..=2600).step_by(7) {
            let w = w as f32;
            let g = grid(w, open);
            let used = 2. * PAD + g.cols as f32 * g.tile_w + (g.cols - 1) as f32 * GAP;
            assert!(
                (used - main_width(w, open)).abs() < 0.01,
                "w={w} open={open} used={used}"
            );
            assert!(g.tile_w >= TILE_W, "w={w} tile={}", g.tile_w);
            assert!((g.cover_h() - g.tile_w * 4. / 3.).abs() < 0.01);
            assert!((g.row_h() - (g.cover_h() + LABEL_H + GAP)).abs() < 0.01);
        }
    }
    assert_eq!(grid(1280., true).cols, 5);
    assert_eq!(grid(100., true).cols, 1);
}

#[test]
fn keys_move_through_the_grid() {
    use GridMove::*;
    use romhop_ui_model::vm::gallery::{GridMove, grid_move};
    // 10 tiles in rows of 4: 0-3, 4-7, 8-9. Two rows per screen.
    let go = |from, dir| grid_move(from, 10, 4, 2, dir);
    assert_eq!((go(0, Left), go(0, Up)), (0, 0));
    assert_eq!((go(3, Right), go(4, Left)), (4, 3), "left and right cross rows");
    assert_eq!((go(1, Down), go(5, Up)), (5, 1));
    assert_eq!(go(7, Down), 9, "a shorter last row takes the last tile");
    assert_eq!(go(9, Down), 9);
    assert_eq!(go(8, Down), 8, "already in the last row");
    assert_eq!((go(5, Home), go(5, End), go(9, Right)), (0, 9, 9));
    assert_eq!((go(1, PageDown), go(9, PageUp)), (9, 1));
    assert_eq!((go(5, PageUp), go(5, PageDown)), (1, 9));
    assert_eq!(grid_move(0, 0, 4, 2, Down), 0);
}

#[test]
fn focus_stays_on_the_same_game_or_goes_to_the_first() {
    use romhop_ui_model::vm::gallery::cursor_index;
    assert_eq!(cursor_index([5, 3, 8].into_iter(), Some(8)), 2);
    assert_eq!(cursor_index([5, 3].into_iter(), Some(8)), 0);
    assert_eq!(cursor_index([5, 3].into_iter(), None), 0);
}
