use std::fs;

use romhop_core::local_index::LocalGame;
use romhop_core::model::Overrides;
use romhop_core::upload_discover::{discover_uploadable, game_file_path, is_real_rom_file};
use serde_json::json;

fn game(system: &str, name: &str, files: &[&str]) -> LocalGame {
    LocalGame {
        system: system.into(),
        game_name: name.into(),
        file_names: files.iter().map(|f| f.to_string()).collect(),
        match_key: name.to_lowercase(),
    }
}

#[test]
fn is_real_rom_file_skips_layout_artifacts_case_insensitive() {
    for f in ["Game.sfc", "Game.cue", "Game.bin"] {
        assert!(is_real_rom_file(f), "{f}");
    }
    for f in ["Game.m3u", "noload.txt", "Game.TXT", "Game.M3U"] {
        assert!(!is_real_rom_file(f), "{f}");
    }
}

#[test]
fn game_file_path_prefers_flat_then_subfolder() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    // Subfolder game: only the nested path exists -> fall back to it.
    let disc_dir = root.join("psx").join("Final Fantasy");
    fs::create_dir_all(&disc_dir).unwrap();
    fs::write(disc_dir.join("Disc1.cue"), b"").unwrap();
    let sub = game("psx", "Final Fantasy", &["Disc1.cue"]);
    assert_eq!(
        game_file_path(&sub, root, "Disc1.cue"),
        disc_dir.join("Disc1.cue")
    );
    // Flat file exists -> flat wins.
    let flat = root.join("psx").join("Mario.sfc");
    fs::write(&flat, b"").unwrap();
    let g = game("psx", "Mario", &["Mario.sfc"]);
    assert_eq!(game_file_path(&g, root, "Mario.sfc"), flat);
}

#[test]
fn discover_buckets_resolvable_missing_and_unresolvable() {
    let platforms = vec![json!({"slug": "snes", "fs_slug": "snes", "id": 7})];
    let overrides: Overrides = Overrides::new();
    let games = vec![
        game("snes", "A", &["A.sfc"]), // platform exists
        game("gba", "B", &["B.gba"]),  // slug derivable, not on RomM
    ];
    let out = discover_uploadable(&games, &platforms, &overrides);
    assert_eq!(out.resolvable.len(), 1);
    assert_eq!(out.resolvable[0].0.game_name, "A");
    assert_eq!(out.resolvable[0].1["id"], 7);
    assert_eq!(
        out.missing_platform,
        vec![(games[1].clone(), "gba".to_string())]
    );
    // invert_to_slugs always yields the identity slug, so unresolvable stays empty.
    assert!(out.unresolvable.is_empty());
}

#[test]
fn discover_override_wins_for_missing_platform_slug() {
    let mut overrides: Overrides = Overrides::new();
    overrides.insert("atari-st".into(), "atarist".into());
    let games = vec![game("atarist", "D", &["D.st"])];
    let out = discover_uploadable(&games, &[], &overrides);
    assert_eq!(
        out.missing_platform,
        vec![(games[0].clone(), "atari-st".to_string())]
    );
}
