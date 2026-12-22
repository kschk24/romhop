use romhop_cli::Ctx;
use romhop_cli::cmd_config::{ConfigCmd, run};
use romhop_core::config::{self, Settings};

struct Fixture {
    _dir: tempfile::TempDir,
    ctx: Ctx,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Ctx {
        settings_path: dir.path().join("settings.ini"),
        mapping_cache_path: dir.path().join("mapping_cache.json"),
        platform_names_path: dir.path().join("platform_names.json"),
    };
    Fixture { _dir: dir, ctx }
}

/// Runs one config command; returns (exit code, stdout, stderr).
fn exec(ctx: &Ctx, cmd: ConfigCmd) -> (i32, String, String) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run(cmd, ctx, &mut out, &mut err).unwrap();
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn set(key: &str, value: &str) -> ConfigCmd {
    ConfigCmd::Set {
        key: key.into(),
        value: value.into(),
    }
}

fn load(ctx: &Ctx) -> Settings {
    config::load_settings(&ctx.settings_path)
}

#[test]
fn path_prints_settings_location() {
    let f = fixture();
    let (code, out, _) = exec(&f.ctx, ConfigCmd::Path);
    assert_eq!(code, 0);
    assert_eq!(out, format!("{}\n", f.ctx.settings_path.display()));
}

#[test]
fn show_prints_ini_with_saved_values() {
    let f = fixture();
    let mut s = config::default_settings();
    s.romm_url = "http://romm.test".into();
    config::save_settings(&s, &f.ctx.settings_path).unwrap();
    let (code, out, _) = exec(&f.ctx, ConfigCmd::Show);
    assert_eq!(code, 0);
    assert!(out.contains("[connection]"));
    assert!(out.contains("romm_url = http://romm.test"));
    assert!(out.contains("roms_root"));
}

#[test]
fn set_path_and_string_keys_save_and_echo() {
    let f = fixture();
    let roms = f.ctx.settings_path.with_file_name("ROMs");
    let (code, out, _) = exec(&f.ctx, set("roms_root", &roms.display().to_string()));
    assert_eq!(code, 0);
    assert_eq!(out, format!("Set roms_root = {}\n", roms.display()));
    assert_eq!(load(&f.ctx).roms_root, roms);

    let (code, out, _) = exec(&f.ctx, set("romm_url", "http://romm.test"));
    assert_eq!(code, 0);
    assert_eq!(out, "Set romm_url = http://romm.test\n");
    assert_eq!(load(&f.ctx).romm_url, "http://romm.test");
}

#[test]
fn set_float_key_roundtrips_and_prints_python_float() {
    let f = fixture();
    let (code, out, _) = exec(&f.ctx, set("sync_delay_seconds", "12"));
    assert_eq!(code, 0);
    assert_eq!(out, "Set sync_delay_seconds = 12.0\n");
    assert_eq!(load(&f.ctx).sync_delay_seconds, 12.0);
}

#[test]
fn set_theme_accepts_only_the_three_families() {
    let f = fixture();
    let (code, out, _) = exec(&f.ctx, set("theme", "espresso"));
    assert_eq!((code, out.as_str()), (0, "Set theme = espresso\n"));
    let (code, _, err) = exec(&f.ctx, set("theme", "neon"));
    assert_eq!(code, 2);
    assert!(err.contains("moss, charcoal, espresso"), "{err}");
    assert_eq!(load(&f.ctx).theme, "espresso");
}

#[test]
fn set_unknown_key_exits_2_and_saves_nothing() {
    let f = fixture();
    let (code, out, err) = exec(&f.ctx, set("bogus", "x"));
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert!(err.starts_with("Unknown setting 'bogus'. Settable: "));
    assert!(!f.ctx.settings_path.exists());
}

#[test]
fn set_unknown_key_rejects_schema_keys_outside_settable_list() {
    // Only the CLI-settable keys are accepted, even though the schema has more.
    let f = fixture();
    for key in ["sync_enabled", "theme_mode", "debug_logging"] {
        let (code, _, err) = exec(&f.ctx, set(key, "true"));
        assert_eq!(code, 2, "key {key}");
        assert!(err.contains("Unknown setting"), "key {key}");
    }
}

#[test]
fn set_bad_float_exits_2_with_python_message() {
    let f = fixture();
    for (bad, shown) in [("soon", "'soon'"), ("", "''")] {
        let (code, out, err) = exec(&f.ctx, set("sync_delay_seconds", bad));
        assert_eq!(code, 2, "value {bad:?}");
        assert_eq!(out, "");
        assert_eq!(err, format!("sync_delay_seconds must be a number, got {shown}\n"));
    }
}

#[test]
fn set_platform_adds_then_removes_override() {
    let f = fixture();
    let (code, out, _) = exec(
        &f.ctx,
        ConfigCmd::SetPlatform {
            slug: "genesis-slug".into(),
            system: "genesis".into(),
        },
    );
    assert_eq!(code, 0);
    assert_eq!(out, "platform_overrides = {'genesis-slug': 'genesis'}\n");
    assert_eq!(
        load(&f.ctx).platform_overrides.get("genesis-slug").map(String::as_str),
        Some("genesis")
    );

    let (code, out, _) = exec(
        &f.ctx,
        ConfigCmd::SetPlatform {
            slug: "genesis-slug".into(),
            system: String::new(),
        },
    );
    assert_eq!(code, 0);
    assert_eq!(out, "platform_overrides = {}\n");
    assert!(!load(&f.ctx).platform_overrides.contains_key("genesis-slug"));
}

#[test]
fn set_core_adds_then_removes_override() {
    let f = fixture();
    let (code, out, _) = exec(
        &f.ctx,
        ConfigCmd::SetCore {
            core: "MyCore".into(),
            system: "n64".into(),
        },
    );
    assert_eq!(code, 0);
    assert_eq!(out, "core_overrides = {'MyCore': 'n64'}\n");
    assert_eq!(
        load(&f.ctx).core_overrides.get("MyCore").map(String::as_str),
        Some("n64")
    );

    let (code, _, _) = exec(
        &f.ctx,
        ConfigCmd::SetCore {
            core: "MyCore".into(),
            system: String::new(),
        },
    );
    assert_eq!(code, 0);
    assert!(!load(&f.ctx).core_overrides.contains_key("MyCore"));
}

#[test]
fn override_repr_quotes_values_containing_single_quote() {
    let f = fixture();
    let (_, out, _) = exec(
        &f.ctx,
        ConfigCmd::SetCore {
            core: "it's".into(),
            system: "n64".into(),
        },
    );
    assert_eq!(out, "core_overrides = {\"it's\": 'n64'}\n");
}
