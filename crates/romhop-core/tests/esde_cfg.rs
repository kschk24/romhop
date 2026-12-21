use std::fs;
use std::path::Path;

use romhop_core::esde_cfg::detect_rom_dir_in;

fn write(home: &Path, rel: &str, xml: &str) {
    let p = home.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, xml).unwrap();
}

fn settings(value: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?>\n<string name=\"Other\" value=\"x\" />\n<string name=\"ROMDirectory\" value=\"{value}\" />\n"
    )
}

#[test]
fn rom_directory_value_expansion_and_defaults() {
    const REL: &str = "ES-DE/settings/es_settings.xml";
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    assert_eq!(detect_rom_dir_in(h), None); // no ES-DE at all

    write(h, REL, &settings("/data/Games &amp; Co"));
    assert_eq!(detect_rom_dir_in(h).unwrap(), Path::new("/data/Games & Co"));
    write(h, REL, &settings("~/Games/Emulation"));
    assert_eq!(detect_rom_dir_in(h).unwrap(), h.join("Games/Emulation"));
    write(h, REL, &settings("%ESPATH%/ROMs2"));
    assert_eq!(detect_rom_dir_in(h).unwrap(), h.join("ES-DE/ROMs2"));
    write(h, REL, &settings(""));
    assert_eq!(detect_rom_dir_in(h).unwrap(), h.join("ROMs"));
    write(h, REL, "<string name=\"Other\" value=\"x\" />");
    assert_eq!(detect_rom_dir_in(h).unwrap(), h.join("ES-DE/ROMs"));
}

#[test]
fn legacy_location_and_bare_install_dir() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    fs::create_dir_all(h.join("ES-DE")).unwrap();
    assert_eq!(detect_rom_dir_in(h).unwrap(), h.join("ES-DE/ROMs"));
    write(h, ".emulationstation/es_settings.xml", &settings("/old/roms"));
    assert_eq!(detect_rom_dir_in(h).unwrap(), Path::new("/old/roms"));
}
