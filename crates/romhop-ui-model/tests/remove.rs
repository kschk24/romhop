//! Real `LibraryService::remove_local` over core: files + mapping-cache entry, saves opt-in, errors collected.
use std::sync::Arc;

use romhop_core::Rom;
use romhop_core::mapping_cache::{MappingCache, seed_entry};
use romhop_ui_model::real::{MemoryTokens, RealPaths, services_with};

fn rom(id: i64, name: &str) -> Rom {
    Rom {
        id,
        name: name.into(),
        platform_slug: "gb".into(),
        fs_name: format!("{name}.gb"),
        fs_name_no_ext: name.into(),
        file_names: vec![format!("{name}.gb")],
        ..Rom::default()
    }
}

#[test]
fn removes_files_and_cache_entry_and_keeps_saves_unless_asked() {
    let dir = tempfile::tempdir().unwrap();
    let paths = RealPaths {
        settings_path: dir.path().join("config/settings.ini"),
        mapping_cache_path: dir.path().join("data/mapping_cache.json"),
        platform_names_path: dir.path().join("data/platform_names.json"),
        cache_dir: dir.path().join("cache"),
        log_dir: Default::default(),
    };
    let svc = services_with(paths.clone(), Arc::new(MemoryTokens::new(None)));
    let mut s = svc.settings.load();
    s.roms_root = dir.path().join("roms");
    s.saves_dir = dir.path().join("saves");
    s.states_dir = dir.path().join("states");
    svc.settings.save(&s).unwrap();

    let gb = s.roms_root.join("gb");
    std::fs::create_dir_all(&gb).unwrap();
    std::fs::create_dir_all(&s.saves_dir).unwrap();
    let (a, b) = (rom(1, "Alpha"), rom(2, "Beta"));
    let mut cache = MappingCache::load(&paths.mapping_cache_path).unwrap();
    for r in [&a, &b] {
        std::fs::write(gb.join(&r.fs_name), b"x").unwrap();
        std::fs::write(s.saves_dir.join(format!("{}.srm", r.name)), b"s").unwrap();
        cache.add(seed_entry(r.id, "gb", &r.fs_name_no_ext, &r.file_names));
    }
    cache.save().unwrap();

    let sum = svc.library.remove_local(std::slice::from_ref(&a), false).unwrap();
    assert_eq!((sum.games_removed, sum.files_removed, sum.saves_removed), (1, 1, 0));
    assert!(sum.errors.is_empty());
    assert_eq!(sum.removed_ids, vec![1]);
    assert!(!gb.join("Alpha.gb").exists() && gb.join("Beta.gb").exists());
    assert!(s.saves_dir.join("Alpha.srm").exists(), "saves kept by default");
    let ids: Vec<i64> = MappingCache::load(&paths.mapping_cache_path)
        .unwrap()
        .entries()
        .iter()
        .map(|e| e.rom_id)
        .collect();
    assert_eq!(ids, vec![2]);

    let sum = svc.library.remove_local(&[b], true).unwrap();
    assert_eq!((sum.games_removed, sum.files_removed, sum.saves_removed), (1, 1, 1));
    assert!(!s.saves_dir.join("Beta.srm").exists());

    // Unusable game name: reported, not fatal, not counted as removed.
    let bad = Rom {
        fs_name_no_ext: "..".into(),
        ..rom(3, "Bad")
    };
    let sum = svc.library.remove_local(&[bad], false).unwrap();
    assert_eq!(sum.games_removed, 0);
    assert!(sum.removed_ids.is_empty(), "failed rom must not be reported removed");
    assert!(sum.errors[0].starts_with("Bad: "), "{:?}", sum.errors);
}
