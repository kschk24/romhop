use romhop_core::Rom;
use romhop_core::library_cache;

fn rom(id: i64) -> Rom {
    Rom {
        id,
        name: format!("R{id}"),
        regions: vec!["USA".into()],
        fs_size_bytes: Some(7),
        ..Default::default()
    }
}

#[test]
fn a_saved_library_loads_again_for_the_same_server_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub/library.json");
    library_cache::save(&path, "https://a", &[rom(1), rom(2)]).unwrap();
    assert_eq!(library_cache::load(&path, "https://a"), Some(vec![rom(1), rom(2)]));
    assert_eq!(library_cache::load(&path, "https://b"), None);
}

#[test]
fn a_missing_or_broken_cache_is_no_cache() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.json");
    assert_eq!(library_cache::load(&path, "https://a"), None);
    std::fs::write(&path, "{\"url\":").unwrap();
    assert_eq!(library_cache::load(&path, "https://a"), None);
}
