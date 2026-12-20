use romhop_core::model::Rom;
use romhop_core::platform_names::{PlatformNames, display_name};

fn rom(slug: &str, platform_name: Option<&str>) -> Rom {
    Rom {
        id: 1,
        name: "G".into(),
        platform_slug: slug.into(),
        fs_name: "G".into(),
        fs_name_no_ext: "G".into(),
        platform_name: platform_name.map(str::to_owned),
        ..Default::default()
    }
}

#[test]
fn name_for_falls_back_to_slug() {
    let dir = tempfile::tempdir().unwrap();
    let names = PlatformNames::load(dir.path().join("p.json")).unwrap();
    assert_eq!(names.name_for("gb"), "gb");
}

#[test]
fn update_from_roms_persists_and_reloads() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.json");
    let mut names = PlatformNames::load(path.clone()).unwrap();
    names.update_from_roms(&[
        rom("gb", Some("Game Boy")),
        rom("snes", Some("Super Nintendo")),
    ]);
    assert_eq!(names.name_for("gb"), "Game Boy");
    assert_eq!(
        PlatformNames::load(path).unwrap().name_for("snes"),
        "Super Nintendo"
    );
}

#[test]
fn update_from_roms_ignores_missing_and_empty_names() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.json");
    let mut names = PlatformNames::load(path.clone()).unwrap();
    names.update_from_roms(&[rom("gba", None), rom("nes", Some(""))]);
    assert_eq!(names.name_for("gba"), "gba");
    assert_eq!(names.name_for("nes"), "nes");
    assert!(!path.exists(), "nothing changed, so nothing saved");
}

#[test]
fn save_writes_python_compatible_json() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub").join("p.json");
    let mut names = PlatformNames::load(path.clone()).unwrap();
    names.update_from_roms(&[
        rom("snes", Some("Super Nintendo")),
        rom("gb", Some("Game Boy")),
    ]);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text,
        "{\n  \"gb\": \"Game Boy\",\n  \"snes\": \"Super Nintendo\"\n}"
    );
    assert!(!dir.path().join("sub").join("p.json.tmp").exists());
}

#[test]
fn display_name_prefers_rom_then_cache_then_slug() {
    let dir = tempfile::tempdir().unwrap();
    let mut names = PlatformNames::load(dir.path().join("p.json")).unwrap();
    names.update_from_roms(&[rom("gb", Some("Game Boy"))]);
    assert_eq!(
        display_name(&rom("gb", Some("GB Color")), Some(&names)),
        "GB Color"
    );
    assert_eq!(display_name(&rom("gb", None), Some(&names)), "Game Boy");
    assert_eq!(display_name(&rom("gb", Some("")), Some(&names)), "Game Boy");
    assert_eq!(display_name(&rom("xyz", None), Some(&names)), "xyz");
    assert_eq!(display_name(&rom("gb", None), None), "gb");
}
