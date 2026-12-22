use std::fs;

use romhop_core::library::{GameWriter, build_m3u, candidate_basenames, local_game_dir, norm, write_single_file};
use romhop_core::{Error, Overrides, Rom};
use tempfile::tempdir;

fn names(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn files(pairs: &[(&str, &[u8])]) -> Vec<(String, Vec<u8>)> {
    pairs.iter().map(|(n, d)| (n.to_string(), d.to_vec())).collect()
}

fn write_game(
    root: &std::path::Path,
    system: &str,
    game: &str,
    files: &[(String, Vec<u8>)],
) -> romhop_core::Result<std::path::PathBuf> {
    let mut writer = GameWriter::new(root, system, game)?;
    for (name, data) in files {
        writer.add(name, &mut data.as_slice())?;
    }
    writer.finish()
}

#[test]
fn build_m3u_relative_forward_slash_lf_no_bom() {
    let content = build_m3u(
        "Final Fantasy VII (Europe)",
        &names(&[
            "Final Fantasy VII (Europe) (Disc 1).cue",
            "Final Fantasy VII (Europe) (Disc 2).cue",
        ]),
    );
    assert_eq!(
        content,
        "Final Fantasy VII (Europe)/Final Fantasy VII (Europe) (Disc 1).cue\n\
         Final Fantasy VII (Europe)/Final Fantasy VII (Europe) (Disc 2).cue\n"
    );
    assert!(!content.starts_with('\u{feff}'));
    assert!(!content.contains('\r'));
}

#[test]
fn build_m3u_excludes_bin_when_cue_present() {
    let content = build_m3u("Game (USA)", &names(&["Game (USA).bin", "Game (USA).cue"]));
    assert!(!content.contains("Game (USA).bin"));
    assert!(content.contains("Game (USA)/Game (USA).cue"));
}

#[test]
fn build_m3u_falls_back_to_descriptor_exts_then_all_files() {
    // no .cue: .chd is a descriptor-ext, so only it is listed
    let chd = build_m3u("G", &names(&["G.bin", "G.chd"]));
    assert_eq!(chd, "G/G.chd\n");
    // no descriptor at all: every file is listed
    let plain = build_m3u("G", &names(&["b.bin", "a.bin"]));
    assert_eq!(plain, "G/a.bin\nG/b.bin\n");
}

#[test]
fn build_m3u_sorts_discs_naturally() {
    let content = build_m3u("G", &names(&["G (Disc 10).cue", "G (Disc 2).cue", "G (Disc 1).cue"]));
    assert_eq!(content, "G/G (Disc 1).cue\nG/G (Disc 2).cue\nG/G (Disc 10).cue\n");
}

#[test]
fn candidate_basenames_covers_m3u_and_disc_names() {
    let set = candidate_basenames(
        "Silent Hill (USA)",
        &names(&["Silent Hill (USA).bin", "Silent Hill (USA).cue"]),
    );
    assert!(set.contains("Silent Hill (USA)")); // m3u / content name
    assert!(set.contains("Silent Hill (USA).bin")); // disc file with ext
    assert_eq!(set.len(), 3); // game name, both file names; stems collapse into the game name
}

#[test]
fn write_game_creates_layout() {
    let tmp = tempdir().unwrap();
    let f = files(&[("Silent Hill (USA).bin", b"BIN"), ("Silent Hill (USA).cue", b"CUE")]);
    let m3u = write_game(tmp.path(), "psx", "Silent Hill (USA)", &f).unwrap();
    assert_eq!(m3u, tmp.path().join("psx").join("Silent Hill (USA).m3u"));
    assert!(m3u.exists());
    let folder = tmp.path().join("psx").join("Silent Hill (USA)");
    assert_eq!(fs::read(folder.join("Silent Hill (USA).bin")).unwrap(), b"BIN");
    assert!(folder.join("noload.txt").exists());
    assert!(
        fs::read_to_string(&m3u)
            .unwrap()
            .contains("Silent Hill (USA)/Silent Hill (USA).cue")
    );
}

#[test]
fn m3u_file_bytes_are_lf_and_no_bom() {
    let tmp = tempdir().unwrap();
    let f = files(&[("Game (USA).bin", b"BIN"), ("Game (USA).cue", b"CUE")]);
    let m3u = write_game(tmp.path(), "psx", "Game (USA)", &f).unwrap();
    let raw = fs::read(&m3u).unwrap();
    assert!(!raw.starts_with(b"\xef\xbb\xbf")); // no UTF-8 BOM on disk
    assert!(!raw.contains(&b'\r')); // LF only
}

#[test]
fn write_game_rejects_unsafe_game_name() {
    let tmp = tempdir().unwrap();
    for bad in ["", "bad/name", "bad\\name", ".", ".."] {
        let err = write_game(tmp.path(), "psx", bad, &files(&[("a.bin", b"X")])).unwrap_err();
        assert!(matches!(err, Error::UnsafeName(_)), "{bad:?} -> {err:?}");
    }
    assert!(!tmp.path().join("psx").exists()); // nothing written
}

#[test]
fn write_game_strips_traversal_in_file_keys() {
    let tmp = tempdir().unwrap();
    write_game(tmp.path(), "psx", "Game (USA)", &files(&[("../escape.bin", b"X")])).unwrap();
    // written as basename inside the game folder, not a sibling/parent
    assert_eq!(
        fs::read(tmp.path().join("psx").join("Game (USA)").join("escape.bin")).unwrap(),
        b"X"
    );
    assert!(!tmp.path().join("psx").join("escape.bin").exists());
}

#[test]
fn write_game_rejects_file_keys_without_basename() {
    let tmp = tempdir().unwrap();
    for bad in ["", "..", "a/.."] {
        let err = write_game(tmp.path(), "psx", "Game", &files(&[(bad, b"X")])).unwrap_err();
        assert!(matches!(err, Error::UnsafeName(_)), "{bad:?} -> {err:?}");
    }
    assert_eq!(fs::read_dir(tmp.path().join("psx")).unwrap().count(), 0); // nothing left behind
}

#[test]
fn write_single_file_is_flat() {
    let tmp = tempdir().unwrap();
    let p = write_single_file(tmp.path(), "gba", "Sonic Advance (USA).zip", b"ROM").unwrap();
    assert_eq!(p, tmp.path().join("gba").join("Sonic Advance (USA).zip"));
    assert_eq!(fs::read(&p).unwrap(), b"ROM");
    // no subfolder, no m3u, no noload
    let entries: Vec<_> = fs::read_dir(tmp.path().join("gba"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(entries, vec![p]);
}

#[test]
fn write_single_file_strips_traversal() {
    let tmp = tempdir().unwrap();
    let p = write_single_file(tmp.path(), "gba", "../escape.gba", b"X").unwrap();
    assert_eq!(p, tmp.path().join("gba").join("escape.gba"));
    assert!(!tmp.path().join("escape.gba").exists());
}

#[test]
fn write_single_file_rejects_names_without_basename() {
    let tmp = tempdir().unwrap();
    for bad in ["", ".", "..", "a/.."] {
        let err = write_single_file(tmp.path(), "gba", bad, b"X").unwrap_err();
        assert!(matches!(err, Error::UnsafeName(_)), "{bad:?} -> {err:?}");
    }
}

#[test]
fn norm_collapses_whitespace_and_casefolds() {
    assert_eq!(norm("Sonic  (Rev 1)"), norm("Sonic (Rev 1)"));
    assert_eq!(norm("  Sonic (Rev 1) "), "sonic (rev 1)");
    assert_eq!(norm("Straße"), norm("STRASSE")); // casefold, not plain lowercase
}

#[test]
fn norm_keeps_revision_and_region_distinct() {
    assert_ne!(norm("Sonic (Rev 1)"), norm("Sonic (Rev 2)"));
    assert_ne!(norm("Game (USA)"), norm("Game (Europe)"));
}

fn rom(fs_name: &str, fs_name_no_ext: &str, platform_slug: &str) -> Rom {
    Rom {
        id: 1,
        name: "Sonic".into(),
        platform_slug: platform_slug.into(),
        fs_name: fs_name.into(),
        fs_name_no_ext: fs_name_no_ext.into(),
        file_names: vec![fs_name.into()],
        ..Default::default()
    }
}

#[test]
fn local_game_dir_multi_disc() {
    // Multi-disc: game subdir exists
    let tmp = tempdir().unwrap();
    let game_dir = tmp.path().join("genesis").join("Sonic");
    fs::create_dir_all(&game_dir).unwrap();
    let r = rom("Sonic.zip", "Sonic", "genesis");
    assert_eq!(local_game_dir(&r, Some(tmp.path()), &Overrides::new()), Some(game_dir));
}

#[test]
fn local_game_dir_single_file() {
    // Single-file: rom sits flat in system dir
    let tmp = tempdir().unwrap();
    let system_dir = tmp.path().join("genesis");
    fs::create_dir_all(&system_dir).unwrap();
    fs::write(system_dir.join("Sonic.md"), b"").unwrap();
    let r = rom("Sonic.md", "Sonic", "genesis");
    assert_eq!(
        local_game_dir(&r, Some(tmp.path()), &Overrides::new()),
        Some(system_dir)
    );
}

#[test]
fn local_game_dir_not_downloaded_or_no_root() {
    let tmp = tempdir().unwrap();
    let r = rom("Sonic.md", "Sonic", "genesis");
    assert_eq!(local_game_dir(&r, Some(tmp.path()), &Overrides::new()), None);
    assert_eq!(local_game_dir(&r, None, &Overrides::new()), None);
}

#[test]
fn unfinished_game_leaves_existing_one_untouched() {
    let tmp = tempdir().unwrap();
    let m3u = write_game(tmp.path(), "psx", "Game", &files(&[("Game.cue", b"OLD")])).unwrap();
    let mut writer = GameWriter::new(tmp.path(), "psx", "Game").unwrap();
    writer.add("Game.cue", &mut &b"NEW"[..]).unwrap();
    drop(writer);
    assert_eq!(fs::read(tmp.path().join("psx/Game/Game.cue")).unwrap(), b"OLD");
    assert_eq!(fs::read_to_string(m3u).unwrap(), "Game/Game.cue\n");
    assert_eq!(fs::read_dir(tmp.path().join("psx")).unwrap().count(), 2); // folder + m3u, no staging
}

#[test]
fn rewriting_a_game_replaces_discs_and_keeps_other_files() {
    let tmp = tempdir().unwrap();
    write_game(tmp.path(), "psx", "Game", &files(&[("Game.cue", b"OLD")])).unwrap();
    fs::write(tmp.path().join("psx/Game/Game.srm"), b"SAVE").unwrap();
    write_game(tmp.path(), "psx", "Game", &files(&[("Game.cue", b"NEW")])).unwrap();
    assert_eq!(fs::read(tmp.path().join("psx/Game/Game.cue")).unwrap(), b"NEW");
    assert_eq!(fs::read(tmp.path().join("psx/Game/Game.srm")).unwrap(), b"SAVE");
    assert_eq!(fs::read_dir(tmp.path().join("psx")).unwrap().count(), 2);
}

/// Records the largest buffer it was asked to fill.
struct Probe(usize, usize);

impl std::io::Read for Probe {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.1 = self.1.max(buf.len());
        let n = buf.len().min(self.0);
        self.0 -= n;
        Ok(n)
    }
}

#[test]
fn game_data_is_copied_in_small_chunks() {
    let tmp = tempdir().unwrap();
    let mut probe = Probe(4 << 20, 0);
    let mut writer = GameWriter::new(tmp.path(), "psx", "Big").unwrap();
    writer.add("Big.bin", &mut probe).unwrap();
    writer.finish().unwrap();
    assert!(probe.1 <= 64 * 1024, "asked for {} bytes", probe.1);
    assert_eq!(fs::metadata(tmp.path().join("psx/Big/Big.bin")).unwrap().len(), 4 << 20);
}
