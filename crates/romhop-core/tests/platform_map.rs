use romhop_core::model::Overrides;
use romhop_core::platform_map::{esde_system_for_slug, system_for_core};

fn ov(pairs: &[(&str, &str)]) -> Overrides {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn identity_when_no_override() {
    assert_eq!(esde_system_for_slug("psx", &Overrides::new()), "psx");
    assert_eq!(
        esde_system_for_slug("totally-unknown", &Overrides::new()),
        "totally-unknown"
    );
}

#[test]
fn override_wins() {
    assert_eq!(
        esde_system_for_slug("genesis-slug", &ov(&[("genesis-slug", "genesis")])),
        "genesis"
    );
    assert_eq!(
        esde_system_for_slug("atari-st", &ov(&[("atari-st", "custom")])),
        "custom"
    );
}

#[test]
fn builtin_default_slug_mismatch() {
    let none = Overrides::new();
    assert_eq!(esde_system_for_slug("atari-st", &none), "atarist");
    assert_eq!(esde_system_for_slug("ngc", &none), "gc");
    assert_eq!(esde_system_for_slug("3ds", &none), "n3ds");
    assert_eq!(esde_system_for_slug("dc", &none), "dreamcast");
    assert_eq!(esde_system_for_slug("sms", &none), "mastersystem");
    assert_eq!(esde_system_for_slug("sfam", &none), "sfc");
}

#[test]
fn system_for_known_core() {
    let none = Overrides::new();
    assert_eq!(system_for_core("Snes9x", &none).as_deref(), Some("snes"));
    assert_eq!(
        system_for_core("Genesis Plus GX", &none).as_deref(),
        Some("genesis")
    );
    assert_eq!(
        system_for_core("Beetle Saturn", &none).as_deref(),
        Some("saturn")
    );
}

#[test]
fn system_for_unknown_core_is_none() {
    let none = Overrides::new();
    assert_eq!(system_for_core("saves", &none), None);
    assert_eq!(system_for_core("Totally Unknown Core", &none), None);
}

#[test]
fn core_override_takes_precedence() {
    assert_eq!(
        system_for_core("MyCore", &ov(&[("MyCore", "n64")])).as_deref(),
        Some("n64")
    );
    assert_eq!(
        system_for_core("Snes9x", &ov(&[("Snes9x", "sfc")])).as_deref(),
        Some("sfc")
    );
}

#[test]
fn default_tables_are_sorted_for_binary_search() {
    // lookup() binary-searches; keep both tables sorted by key.
    let src = include_str!("../src/platform_map.rs");
    for table in ["DEFAULT_PLATFORM_OVERRIDES", "CORE_TO_SYSTEM"] {
        let start = src.find(&format!("const {table}")).unwrap();
        let body = &src[start..];
        let body = &body[..body.find("];").unwrap()];
        let keys: Vec<&str> = body
            .lines()
            .filter_map(|l| l.trim().strip_prefix("(\"")?.split('"').next())
            .collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted, "{table} must stay sorted");
    }
}
