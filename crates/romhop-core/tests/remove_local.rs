use std::fs;
use std::path::Path;

use romhop_core::config::default_settings;
use romhop_core::library::{GameWriter, write_single_file};
use romhop_core::mapping_cache::{MappingCache, seed_entry};
use romhop_core::model::Rom;
use romhop_core::remove_local::{RemoveOptions, remove_games, remove_local};

fn rom(id: i64, fs_name: &str, multi: bool) -> Rom {
    let stem = Path::new(fs_name).file_stem().unwrap().to_string_lossy().to_string();
    Rom {
        id,
        name: stem.clone(),
        platform_slug: "snes".into(),
        fs_name: fs_name.into(),
        fs_name_no_ext: stem,
        file_names: vec![fs_name.into()],
        has_multiple_files: multi,
        url_cover: None,
        platform_name: None,
        regions: vec![],
        languages: vec![],
        tags: vec![],
        revision: None,
        screenshots: vec![],
        created_at: None,
        fs_size_bytes: None,
        release_year: None,
        missing_from_fs: false,
    }
}

struct Env {
    _t: tempfile::TempDir,
    settings: romhop_core::config::Settings,
    cache: MappingCache,
}

fn env() -> Env {
    let t = tempfile::tempdir().unwrap();
    let mut settings = default_settings();
    settings.roms_root = t.path().join("roms");
    settings.saves_dir = t.path().join("saves");
    settings.states_dir = t.path().join("states");
    fs::create_dir_all(&settings.saves_dir).unwrap();
    fs::create_dir_all(settings.saves_dir.join("Snes9x")).unwrap();
    fs::create_dir_all(&settings.states_dir).unwrap();
    let cache = MappingCache::load(&t.path().join("cache.json")).unwrap();
    Env { _t: t, settings, cache }
}

#[test]
fn removes_single_file_and_multi_disc_and_cache_entry_keeps_saves_by_default() {
    let mut e = env();
    let flat = rom(1, "Zelda.sfc", false);
    let multi = rom(2, "Disc Game.cue", true);
    let other = rom(3, "Other.sfc", false);
    write_single_file(&e.settings.roms_root, "snes", "Zelda.sfc", b"x").unwrap();
    write_single_file(&e.settings.roms_root, "snes", "Other.sfc", b"x").unwrap();
    let mut disc_game = GameWriter::new(&e.settings.roms_root, "snes", "Disc Game").unwrap();
    disc_game.add("a.cue", &mut &b"1"[..]).unwrap();
    disc_game.add("a.bin", &mut &b"2"[..]).unwrap();
    disc_game.finish().unwrap();
    for r in [&flat, &multi, &other] {
        e.cache.add(seed_entry(r.id, "snes", &r.fs_name_no_ext, &r.file_names));
    }
    let save = e.settings.saves_dir.join("Zelda.srm");
    fs::write(&save, b"s").unwrap();

    let rep = remove_local(&e.settings, &mut e.cache, &flat, &RemoveOptions::default());
    assert_eq!((rep.files_removed, rep.saves_removed), (1, 0));
    assert!(rep.errors.is_empty());
    assert!(!e.settings.roms_root.join("snes/Zelda.sfc").exists());
    assert!(e.settings.roms_root.join("snes/Other.sfc").exists());
    assert!(save.exists(), "saves untouched unless opted in");

    let rep = remove_local(&e.settings, &mut e.cache, &multi, &RemoveOptions::default());
    assert_eq!(rep.files_removed, 4); // a.cue, a.bin, noload.txt, .m3u
    assert!(!e.settings.roms_root.join("snes/Disc Game").exists());
    assert!(!e.settings.roms_root.join("snes/Disc Game.m3u").exists());

    // Second removal: files already gone is not an error.
    let rep = remove_local(&e.settings, &mut e.cache, &flat, &RemoveOptions::default());
    assert_eq!(rep, Default::default());
    let ids: Vec<i64> = e.cache.entries().iter().map(|x| x.rom_id).collect();
    assert_eq!(ids, vec![3]);
}

#[test]
fn delete_saves_removes_matching_saves_and_states_only() {
    let mut e = env();
    let r = rom(1, "Zelda.sfc", false);
    write_single_file(&e.settings.roms_root, "snes", "Zelda.sfc", b"x").unwrap();
    e.cache.add(seed_entry(1, "snes", "Zelda", &r.file_names));
    let (s, st) = (&e.settings.saves_dir, &e.settings.states_dir);
    for p in [
        s.join("Zelda.srm"),
        s.join("Snes9x/zelda.sav"),
        s.join("Zelda 2.srm"),
        st.join("Zelda.state3"),
        st.join("Zelda.state"),
    ] {
        fs::write(p, b"x").unwrap();
    }
    let rep = remove_local(&e.settings, &mut e.cache, &r, &RemoveOptions { delete_saves: true });
    assert_eq!(rep.saves_removed, 4);
    assert!(s.join("Zelda 2.srm").exists());
    assert!(!s.join("Snes9x/zelda.sav").exists());
}

#[test]
fn unsafe_name_and_unset_roms_root_report_errors_and_still_drop_entry() {
    let mut e = env();
    let mut bad = rom(1, "x.sfc", false);
    bad.fs_name_no_ext = "..".into();
    e.cache.add(seed_entry(1, "snes", "x", &bad.file_names));
    let rep = remove_local(&e.settings, &mut e.cache, &bad, &RemoveOptions::default());
    assert_eq!(rep.files_removed, 0);
    assert_eq!(rep.errors.len(), 1);
    assert!(e.cache.entries().is_empty());

    e.settings.roms_root = "".into();
    let rep = remove_local(
        &e.settings,
        &mut e.cache,
        &rom(2, "y.sfc", false),
        &RemoveOptions::default(),
    );
    assert_eq!(rep.errors.len(), 1);
}

#[test]
fn delete_saves_keeps_same_named_saves_of_other_systems() {
    let mut e = env();
    let mut gb = rom(1, "Tetris.gb", false);
    gb.platform_slug = "gb".into();
    e.cache.add(seed_entry(1, "gb", "Tetris", &gb.file_names));
    e.cache.add(seed_entry(2, "nes", "Tetris", &["Tetris.nes".into()]));
    e.settings.core_overrides.insert("Gambatte".into(), "gb".into());

    let (s, st) = (&e.settings.saves_dir, &e.settings.states_dir);
    let gone = [s.join("Gambatte/Tetris.srm"), st.join("Gambatte/Tetris.state1")];
    let kept = [
        s.join("Nestopia/Tetris.srm"),
        st.join("Nestopia/Tetris.state"),
        s.join("Mystery Core/Tetris.srm"),
        s.join("Tetris.srm"),
    ];
    for p in gone.iter().chain(&kept) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"x").unwrap();
    }

    let rep = remove_local(&e.settings, &mut e.cache, &gb, &RemoveOptions { delete_saves: true });
    assert_eq!(rep.saves_removed, 2);
    assert!(gone.iter().all(|p| !p.exists()));
    assert!(kept.iter().all(|p| p.exists()));
    assert_eq!(rep.saves_kept, kept.into_iter().collect());
}

#[test]
fn delete_saves_removes_unshared_names_in_unknown_folders() {
    let mut e = env();
    let r = rom(1, "Zelda.sfc", false);
    e.cache.add(seed_entry(1, "snes", "Zelda", &r.file_names));
    let p = e.settings.saves_dir.join("Mystery Core/Zelda.srm");
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, b"x").unwrap();

    let rep = remove_local(&e.settings, &mut e.cache, &r, &RemoveOptions { delete_saves: true });
    assert_eq!(rep.saves_removed, 1);
    assert!(rep.saves_kept.is_empty());
}

#[test]
fn a_failing_game_does_not_stop_the_batch() {
    let e = env();
    let cache_path = e._t.path().join("cache.json");
    let mut bad = rom(1, "Zelda.sfc", false);
    bad.fs_name_no_ext = "..".into();
    let good = rom(2, "Other.sfc", false);
    write_single_file(&e.settings.roms_root, "snes", "Other.sfc", b"x").unwrap();

    let sum = remove_games(
        &e.settings,
        &cache_path,
        &[bad.clone(), good],
        &RemoveOptions::default(),
    )
    .unwrap();
    assert_eq!((sum.games_removed, sum.files_removed), (1, 1));
    assert_eq!(sum.removed_ids, vec![2]);
    assert_eq!(sum.errors.len(), 1);
    assert!(
        sum.errors[0].starts_with(&format!("{}: Unsafe game name", bad.name)),
        "{:?}",
        sum.errors
    );
    assert!(cache_path.exists());
}
