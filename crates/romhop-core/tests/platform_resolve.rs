use romhop_core::model::Overrides;
use romhop_core::platform_resolve::{invert_to_slugs, resolve_platform};
use serde_json::json;

fn ov(pairs: &[(&str, &str)]) -> Overrides {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[test]
fn identity_slug_returned_when_no_override() {
    let slugs = invert_to_slugs("psx", &Overrides::new());
    assert!(slugs.contains(&"psx".to_owned()));
}

#[test]
fn default_override_inverted() {
    // atari-st -> atarist in DEFAULT_PLATFORM_OVERRIDES
    let slugs = invert_to_slugs("atarist", &Overrides::new());
    assert!(slugs.contains(&"atari-st".to_owned()));
}

#[test]
fn user_override_takes_priority() {
    let slugs = invert_to_slugs("atarist", &ov(&[("myslug", "atarist")]));
    assert_eq!(slugs[0], "myslug");
    assert!(slugs.contains(&"atari-st".to_owned()));
}

#[test]
fn identity_always_present() {
    let slugs = invert_to_slugs("snes", &ov(&[("custom", "snes")]));
    assert!(slugs.contains(&"snes".to_owned()));
}

#[test]
fn multiple_slugs_map_same_dir() {
    let slugs = invert_to_slugs("neogeo", &Overrides::new());
    for want in ["neogeoaes", "neogeomvs", "neogeo"] {
        assert!(slugs.contains(&want.to_owned()), "missing {want}");
    }
}

#[test]
fn invert_has_no_duplicates() {
    // user override equal to the identity slug must not repeat it
    let slugs = invert_to_slugs("snes", &ov(&[("snes", "snes")]));
    assert_eq!(slugs.iter().filter(|s| *s == "snes").count(), 1);
}

#[test]
fn resolve_platform_finds_by_slug() {
    let platforms = [json!({"id": 10, "slug": "psx", "fs_slug": "psx"})];
    let result = resolve_platform("psx", &platforms, &Overrides::new()).expect("found");
    assert_eq!(result["id"], 10);
}

#[test]
fn resolve_platform_finds_by_fs_slug() {
    let platforms = [json!({"id": 5, "slug": null, "fs_slug": "atari-st"})];
    let result = resolve_platform("atarist", &platforms, &Overrides::new()).expect("found");
    assert_eq!(result["id"], 5);
}

#[test]
fn resolve_platform_returns_none_when_absent() {
    let platforms = [json!({"id": 1, "slug": "snes", "fs_slug": "snes"})];
    assert!(resolve_platform("psx", &platforms, &Overrides::new()).is_none());
}

#[test]
fn resolve_platform_user_override_wins() {
    let platforms = [
        json!({"id": 99, "slug": "customslug", "fs_slug": "customslug"}),
        json!({"id": 1, "slug": "mydir", "fs_slug": "mydir"}),
    ];
    let result =
        resolve_platform("mydir", &platforms, &ov(&[("customslug", "mydir")])).expect("found");
    assert_eq!(result["id"], 99);
}

#[test]
fn resolve_platform_identity_fallback() {
    let platforms = [json!({"id": 7, "slug": "genesis", "fs_slug": "genesis"})];
    let result = resolve_platform("genesis", &platforms, &Overrides::new()).expect("found");
    assert_eq!(result["id"], 7);
}
