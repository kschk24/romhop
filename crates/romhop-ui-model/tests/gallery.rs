//! Gallery VM, ported from Python tests/test_gui_views.py + test_gui_filter_bar.py.
use romhop_ui_model::Rom;
use romhop_ui_model::vm::gallery::{GalleryFilter, GalleryVm, PAD, SortOrder, TILE_W, columns_for_width, rows_for};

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
    sonic.tags = vec!["Hack".into()];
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
    vm.set_filter(GalleryFilter {
        tags: vec!["Hack".into()],
        ..Default::default()
    });
    assert_eq!(names(&vm), ["Sonic"]);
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
fn set_roms_clears_selection_and_stale_downloaded() {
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
    a.tags = vec!["Hack".into()];
    let mut b = rom(2, "B", "nes");
    b.regions = vec!["USA".into()];
    b.languages = vec!["English".into()];
    vm.set_roms(vec![a, b], []);
    assert_eq!(vm.available_regions(), ["Europe", "USA"]);
    assert_eq!(vm.available_languages(), ["English"]);
    assert_eq!(vm.available_tags(), ["Hack"]);
}
