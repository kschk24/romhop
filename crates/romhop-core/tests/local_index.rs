use std::collections::BTreeSet;
use std::path::Path;

use romhop_core::local_index::{LocalGame, downloaded_rom_ids, index_local_library, match_to_roms};
use romhop_core::{Overrides, Rom};

fn touch(p: impl AsRef<Path>, data: &[u8]) {
    let p = p.as_ref();
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

fn none() -> Overrides {
    Overrides::new()
}

fn rom(id: i64, slug: &str, fs_name: &str, no_ext: &str) -> Rom {
    Rom {
        id,
        name: no_ext.into(),
        platform_slug: slug.into(),
        fs_name: fs_name.into(),
        fs_name_no_ext: no_ext.into(),
        file_names: vec![fs_name.into()],
        ..Default::default()
    }
}

fn lg(system: &str, name: &str, files: &[&str], key: &str) -> LocalGame {
    LocalGame {
        system: system.into(),
        game_name: name.into(),
        file_names: files.iter().map(|s| s.to_string()).collect(),
        match_key: key.into(),
    }
}

#[test]
fn flat_file_indexed_as_one_game() {
    let d = tempfile::tempdir().unwrap();
    touch(d.path().join("genesis/Sonic (USA).md"), b"x");
    let games = index_local_library(d.path(), &none(), None);
    assert_eq!(
        games,
        vec![lg("genesis", "Sonic (USA).md", &["Sonic (USA).md"], "sonic (usa).md")]
    );
}

#[test]
fn subfolder_m3u_orphan_and_txt_handling() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().join("psx/Final Fantasy VII (USA)");
    touch(base.join("Final Fantasy VII (USA) (Disc 1).chd"), b"a");
    touch(base.join("Final Fantasy VII (USA) (Disc 2).chd"), b"b");
    touch(base.join("noload.txt"), b"");
    touch(base.join("Vimm's Lair.txt"), b"promo");
    touch(d.path().join("psx/Final Fantasy VII (USA).m3u"), b"x");
    touch(d.path().join("psx/Lonely (USA).m3u"), b"x");
    touch(d.path().join("psx/systeminfo.txt"), b"x");
    touch(d.path().join("loose.txt"), b"x");
    let games = index_local_library(d.path(), &none(), None);
    assert_eq!(
        games,
        vec![
            lg(
                "psx",
                "Final Fantasy VII (USA)",
                &[
                    "Final Fantasy VII (USA) (Disc 1).chd",
                    "Final Fantasy VII (USA) (Disc 2).chd"
                ],
                "final fantasy vii (usa)"
            ),
            lg("psx", "Lonely (USA)", &[], "lonely (usa)"),
        ]
    );
}

#[test]
fn system_filter() {
    let d = tempfile::tempdir().unwrap();
    touch(d.path().join("genesis/Sonic (USA).md"), b"x");
    touch(d.path().join("snes/Mario (USA).sfc"), b"y");
    let g = index_local_library(d.path(), &none(), Some("genesis"));
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].system, "genesis");
    assert!(index_local_library(d.path(), &none(), Some("n64")).is_empty());
    let all: BTreeSet<_> = index_local_library(d.path(), &none(), None)
        .into_iter()
        .map(|g| g.system)
        .collect();
    assert_eq!(all, BTreeSet::from(["genesis".to_string(), "snes".to_string()]));
}

const CUE_SINGLE: &[u8] = b"FILE \"Crash Bandicoot (USA) (Track 1).bin\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\nFILE \"Crash Bandicoot (USA) (Track 2).bin\" BINARY\n  TRACK 02 AUDIO\n    INDEX 01 00:00:00\n";
const CUE_D1: &[u8] = b"FILE \"Metal Gear Solid (USA) (Disc 1) (Track 1).bin\" BINARY\n";
const CUE_D2: &[u8] = b"FILE \"Metal Gear Solid (USA) (Disc 2) (Track 1).bin\" BINARY\n";
const M3U: &[u8] = b"Metal Gear Solid (USA) (Disc 1).cue\nMetal Gear Solid (USA) (Disc 2).cue\n";

#[test]
fn flat_cue_bin_coalesces_and_matches_rom() {
    let d = tempfile::tempdir().unwrap();
    let s = d.path().join("psx");
    touch(s.join("Crash Bandicoot (USA).cue"), CUE_SINGLE);
    touch(s.join("Crash Bandicoot (USA) (Track 1).bin"), b"\0");
    touch(s.join("Crash Bandicoot (USA) (Track 2).bin"), b"\0");
    touch(s.join("noload.txt"), b"");
    let games = index_local_library(d.path(), &none(), None);
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].game_name, "Crash Bandicoot (USA)");
    assert_eq!(games[0].match_key, "crash bandicoot (usa)");
    assert_eq!(
        games[0].file_names,
        vec![
            "Crash Bandicoot (USA) (Track 1).bin",
            "Crash Bandicoot (USA) (Track 2).bin",
            "Crash Bandicoot (USA).cue"
        ]
    );
    let r = rom(1, "psx", "Crash Bandicoot (USA).cue", "Crash Bandicoot (USA)");
    let m = match_to_roms(&games, &[r], &none());
    assert_eq!(m.matched.len(), 1);
    assert!(m.unmatched.is_empty());
}

#[test]
fn flat_m3u_multi_disc_coalesces() {
    let d = tempfile::tempdir().unwrap();
    let s = d.path().join("psx");
    touch(s.join("Metal Gear Solid (USA).m3u"), M3U);
    touch(s.join("Metal Gear Solid (USA) (Disc 1).cue"), CUE_D1);
    touch(s.join("Metal Gear Solid (USA) (Disc 1) (Track 1).bin"), b"\0");
    touch(s.join("Metal Gear Solid (USA) (Disc 2).cue"), CUE_D2);
    touch(s.join("Metal Gear Solid (USA) (Disc 2) (Track 1).bin"), b"\0");
    let games = index_local_library(d.path(), &none(), None);
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].game_name, "Metal Gear Solid (USA)");
    assert_eq!(
        games[0].file_names,
        vec![
            "Metal Gear Solid (USA) (Disc 1) (Track 1).bin",
            "Metal Gear Solid (USA) (Disc 1).cue",
            "Metal Gear Solid (USA) (Disc 2) (Track 1).bin",
            "Metal Gear Solid (USA) (Disc 2).cue",
        ]
    );
}

#[test]
fn missing_cue_track_or_m3u_disc_does_not_crash() {
    let d = tempfile::tempdir().unwrap();
    touch(d.path().join("psx/Crash Bandicoot (USA).cue"), CUE_SINGLE);
    touch(d.path().join("psx/Metal Gear Solid (USA).m3u"), M3U);
    let games = index_local_library(d.path(), &none(), None);
    assert_eq!(games.len(), 2);
    let crash = games.iter().find(|g| g.game_name == "Crash Bandicoot (USA)").unwrap();
    assert_eq!(crash.file_names, vec!["Crash Bandicoot (USA).cue"]);
    let mgs = games.iter().find(|g| g.game_name == "Metal Gear Solid (USA)").unwrap();
    assert!(mgs.file_names.is_empty());
}

#[test]
fn match_rules() {
    // fs_name match, whitespace-insensitive
    let local = lg("genesis", "Sonic  (USA).md", &["Sonic  (USA).md"], "sonic (usa).md");
    let r = rom(7, "genesis", "Sonic (USA).md", "Sonic (USA)");
    assert_eq!(
        match_to_roms(std::slice::from_ref(&local), std::slice::from_ref(&r), &none()).matched,
        vec![(local, r)]
    );

    // subfolder matches fs_name_no_ext
    let local = lg("psx", "FF7 (USA)", &["FF7 (USA) (Disc 1).chd"], "ff7 (usa)");
    let r = rom(9, "psx", "FF7 (USA).m3u", "FF7 (USA)");
    assert_eq!(
        match_to_roms(std::slice::from_ref(&local), std::slice::from_ref(&r), &none()).matched,
        vec![(local, r)]
    );

    // revision differs: unmatched
    let local = lg("genesis", "Sonic (Rev 1).md", &["Sonic (Rev 1).md"], "sonic (rev 1).md");
    let r = rom(7, "genesis", "Sonic (Rev 2).md", "Sonic (Rev 2)");
    let m = match_to_roms(std::slice::from_ref(&local), &[r], &none());
    assert!(m.matched.is_empty());
    assert_eq!(m.unmatched, vec![local]);

    // wrong system
    let local = lg("snes", "Sonic (USA).md", &["Sonic (USA).md"], "sonic (usa).md");
    let r = rom(7, "genesis", "Sonic (USA).md", "Sonic (USA)");
    assert!(match_to_roms(&[local], &[r], &none()).matched.is_empty());

    // ambiguous rom side
    let local = lg("genesis", "Sonic (USA).md", &["Sonic (USA).md"], "sonic (usa).md");
    let r1 = rom(1, "genesis", "Sonic (USA).md", "Sonic (USA)");
    let r2 = rom(2, "genesis", "Sonic (USA).md", "Sonic (USA)");
    let m = match_to_roms(std::slice::from_ref(&local), &[r1, r2], &none());
    assert!(m.matched.is_empty());
    assert_eq!(m.unmatched, vec![local]);
}

#[test]
fn overrides_apply_to_system_scope() {
    let local = lg("genesis", "Sonic (USA).md", &["Sonic (USA).md"], "sonic (usa).md");
    let r = rom(7, "md", "Sonic (USA).md", "Sonic (USA)");
    let mut ov = Overrides::new();
    ov.insert("md".into(), "genesis".into());
    assert_eq!(
        match_to_roms(std::slice::from_ref(&local), std::slice::from_ref(&r), &ov).matched,
        vec![(local, r)]
    );
}

#[test]
fn collision_reported_across_systems() {
    let l1 = lg("genesis", "Sonic.md", &["Sonic.md"], "sonic.md");
    let l2 = lg("snes", "Sonic.sfc", &["Sonic.sfc"], "sonic.sfc");
    let r1 = rom(1, "genesis", "Sonic.md", "Sonic");
    let r2 = rom(2, "snes", "Sonic.sfc", "Sonic");
    let m = match_to_roms(&[l1, l2], &[r1, r2], &none());
    assert!(
        m.collisions
            .iter()
            .any(|c| c.basename == "sonic" && c.rom_ids == vec![1, 2])
    );
}

#[test]
fn downloaded_rom_ids_cases() {
    let d = tempfile::tempdir().unwrap();
    touch(d.path().join("genesis/Sonic.md"), b"x");
    touch(d.path().join("psx/Final Fantasy VII/disc1.bin"), b"x");
    let roms = vec![
        rom(1, "genesis", "Sonic.md", "Sonic"),
        rom(2, "nes", "Mario.nes", "Mario"),
        rom(7, "psx", "Final Fantasy VII.m3u", "Final Fantasy VII"),
    ];
    assert_eq!(downloaded_rom_ids(&roms, d.path(), &none()), BTreeSet::from([1, 7]));
    assert!(downloaded_rom_ids(&roms, &d.path().join("nope"), &none()).is_empty());
}

#[test]
fn partial_downloads_are_not_listed() {
    let d = tempfile::tempdir().unwrap();
    touch(d.path().join("gba/Big.gba.part"), b"x");
    touch(d.path().join("gba/Big.gba.part.json"), b"{}");
    touch(d.path().join("gba/Big.gba.part.json.tmp"), b"");
    // the playlist of a game, half written
    touch(d.path().join("psx/Game.m3u.tmp"), b"");
    touch(d.path().join("psx/Game/disc1.bin"), b"x");
    touch(d.path().join("psx/Game/disc2.bin.part"), b"x");
    touch(d.path().join("psx/Game/disc2.bin.part.json"), b"{}");
    // staging folder of an extraction that was killed
    touch(d.path().join("psx/Other.staging.part/disc1.bin"), b"x");

    let games = index_local_library(d.path(), &none(), None);

    assert_eq!(games, vec![lg("psx", "Game", &["disc1.bin"], "game")]);
}
