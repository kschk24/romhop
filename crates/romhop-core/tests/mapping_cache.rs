use std::collections::BTreeSet;

use romhop_core::mapping_cache::{MappingCache, RomEntry, seed_entry, update_entry};

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn entry(rom_id: i64, system: &str, game_name: &str, names: &[&str]) -> RomEntry {
    RomEntry {
        rom_id,
        system: system.to_string(),
        game_name: game_name.to_string(),
        candidate_basenames: set(names),
    }
}

#[test]
fn add_save_load_round_trip_persists_entry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.json");
    let mut cache = MappingCache::load(&path).unwrap();
    cache.add(entry(
        18,
        "psx",
        "Metal Gear Solid (USA)",
        &["Metal Gear Solid (USA)", "Metal Gear Solid (USA) (Disc 1)"],
    ));
    cache.save().unwrap();

    let reloaded = MappingCache::load(&path).unwrap();
    let found = reloaded.find_by_basename("Metal Gear Solid (USA)", None).unwrap();
    assert_eq!(found.rom_id, 18);
    assert_eq!(found.system, "psx");
}

#[test]
fn missing_file_loads_empty_and_unknown_basename_is_none() {
    let dir = tempfile::tempdir().unwrap();
    let cache = MappingCache::load(&dir.path().join("nope.json")).unwrap();
    assert!(cache.entries().is_empty());
    assert!(cache.find_by_basename("Nope", None).is_none());
}

#[test]
fn add_replaces_entry_with_same_rom_id() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    cache.add(entry(1, "genesis", "Sonic", &["Sonic"]));
    cache.add(entry(1, "genesis", "Sonic 2", &["Sonic 2"]));
    let all = cache.entries();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].game_name, "Sonic 2");
}

#[test]
fn seed_entry_builds_candidate_basenames() {
    let e = seed_entry(7, "genesis", "Sonic (USA)", &["Sonic (USA).md".to_string()]);
    assert_eq!(e.rom_id, 7);
    assert_eq!(e.system, "genesis");
    assert!(e.candidate_basenames.contains("Sonic (USA)"));
    assert!(e.candidate_basenames.contains("Sonic (USA).md"));
}

#[test]
fn find_normalizes_whitespace_and_case() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    cache.add(entry(1, "genesis", "Sonic (USA)", &["Sonic (USA)"]));
    assert_eq!(cache.find_by_basename("sonic  (usa)", None).unwrap().rom_id, 1);
}

#[test]
fn candidates_for_returns_all_matches() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    cache.add(entry(1, "genesis", "Sonic", &["Sonic"]));
    cache.add(entry(2, "snes", "Sonic", &["Sonic"]));
    let ids: BTreeSet<i64> = cache.candidates_for("Sonic").iter().map(|e| e.rom_id).collect();
    assert_eq!(ids, BTreeSet::from([1, 2]));
}

#[test]
fn find_disambiguates_by_system_and_is_none_when_ambiguous() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = MappingCache::load(&dir.path().join("c.json")).unwrap();
    cache.add(entry(1, "genesis", "Sonic", &["Sonic"]));
    cache.add(entry(2, "snes", "Sonic", &["Sonic"]));
    assert_eq!(cache.find_by_basename("Sonic", Some("snes")).unwrap().rom_id, 2);
    assert!(cache.find_by_basename("Sonic", None).is_none());
    assert!(cache.find_by_basename("Sonic", Some("psx")).is_none());
}

#[test]
fn save_creates_parent_dirs_and_leaves_no_tmp_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("cache.json");
    let mut cache = MappingCache::load(&path).unwrap();
    cache.add(entry(1, "genesis", "Sonic", &["Sonic"]));
    cache.save().unwrap();
    assert!(path.exists());
    assert!(!dir.path().join("nested").join("cache.json.tmp").exists());
}

#[test]
fn save_escapes_non_ascii_like_python_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.json");
    let mut cache = MappingCache::load(&path).unwrap();
    cache.add(entry(1, "gba", "Pokémon", &["Pokémon"]));
    cache.save().unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.is_ascii(), "{text}");
    assert!(text.contains("Pok\\u00e9mon"));
    assert_eq!(MappingCache::load(&path).unwrap().entries()[0].game_name, "Pokémon");
}

#[test]
fn load_drops_rom_id_zero_entries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.json");
    std::fs::write(
        &path,
        r#"[{"rom_id":0,"system":"gb","game_name":"Tetris","candidate_basenames":["Tetris"]},
            {"rom_id":7,"system":"gb","game_name":"Tetris","candidate_basenames":["Tetris"]}]"#,
    )
    .unwrap();

    let cache = MappingCache::load(&path).unwrap();

    assert_eq!(cache.entries().len(), 1);
    assert_eq!(cache.find_by_basename("Tetris", Some("gb")).unwrap().rom_id, 7);
}

#[test]
fn an_entry_that_is_there_already_is_not_written_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.json");
    // Not as `save` lays it out: a write would show.
    let text = r#"[{"rom_id":1,"system":"gb","game_name":"A","candidate_basenames":["A"]}]"#;
    std::fs::write(&path, text).unwrap();
    update_entry(&path, seed_entry(1, "gb", "A", &[])).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    update_entry(&path, seed_entry(1, "gb", "B", &[])).unwrap();
    assert_ne!(std::fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn corrupt_file_loads_empty_and_is_backed_up() {
    let whole = br#"[{"rom_id":1,"system":"gb","game_name":"A","candidate_basenames":["A"]}]"#;
    let broken: [&[u8]; 4] = [b"", &whole[..40], b"{}", b"[\"\xff\"]"];
    for bytes in broken {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.json");
        std::fs::write(&path, bytes).unwrap();

        assert!(MappingCache::load(&path).unwrap().entries().is_empty());
        assert_eq!(std::fs::read(dir.path().join("cache.json.bak")).unwrap(), bytes);

        update_entry(&path, seed_entry(2, "gb", "B", &[])).unwrap();
        assert_eq!(MappingCache::load(&path).unwrap().entries()[0].rom_id, 2);
    }
}

#[test]
fn a_file_that_cannot_be_read_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(MappingCache::load(dir.path()).is_err());
}

#[test]
fn temp_file_of_a_killed_write_does_not_matter() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.json");
    update_entry(&path, seed_entry(1, "gb", "A", &[])).unwrap();
    std::fs::write(dir.path().join("cache.json.tmp"), "[{\"rom_id\":").unwrap();

    assert_eq!(MappingCache::load(&path).unwrap().entries()[0].rom_id, 1);
    update_entry(&path, seed_entry(2, "gb", "B", &[])).unwrap();
    assert_eq!(MappingCache::load(&path).unwrap().entries().len(), 2);
}
