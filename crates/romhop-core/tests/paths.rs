use romhop_core::paths::{self, Env, Os};
use std::ffi::OsString;
use std::path::PathBuf;

fn env(home: &str) -> Env {
    Env {
        home: PathBuf::from(home),
        ..Env::default()
    }
}

#[test]
fn linux_defaults_to_dot_config_and_local_share() {
    let e = env("/h/u");
    assert_eq!(
        paths::config_dir_for(Os::Linux, &e),
        PathBuf::from("/h/u/.config/romhop")
    );
    assert_eq!(
        paths::data_dir_for(Os::Linux, &e),
        PathBuf::from("/h/u/.local/share/romhop")
    );
}

#[test]
fn linux_xdg_overrides_and_blank_falls_back() {
    let mut e = env("/h/u");
    e.xdg_config_home = Some(OsString::from("/x/cfg"));
    e.xdg_data_home = Some(OsString::from("  /x/data  "));
    assert_eq!(paths::config_dir_for(Os::Linux, &e), PathBuf::from("/x/cfg/romhop"));
    assert_eq!(paths::data_dir_for(Os::Linux, &e), PathBuf::from("/x/data/romhop"));

    e.xdg_config_home = Some(OsString::from("   "));
    e.xdg_data_home = Some(OsString::new());
    assert_eq!(
        paths::config_dir_for(Os::Linux, &e),
        PathBuf::from("/h/u/.config/romhop")
    );
    assert_eq!(
        paths::data_dir_for(Os::Linux, &e),
        PathBuf::from("/h/u/.local/share/romhop")
    );
}

#[test]
fn windows_uses_localappdata_for_config_and_data() {
    let mut e = env("C:/Users/u");
    e.local_app_data = Some(OsString::from("C:/Users/u/AppData/Local"));
    let want = PathBuf::from("C:/Users/u/AppData/Local/romhop/romhop");
    assert_eq!(paths::config_dir_for(Os::Windows, &e), want);
    assert_eq!(paths::data_dir_for(Os::Windows, &e), want);
}

#[test]
fn windows_without_or_empty_localappdata_falls_back_to_home() {
    let want = PathBuf::from("C:/Users/u/AppData/Local/romhop/romhop");
    let e = env("C:/Users/u");
    assert_eq!(paths::config_dir_for(Os::Windows, &e), want);
    let mut e = env("C:/Users/u");
    e.local_app_data = Some(OsString::new());
    assert_eq!(paths::data_dir_for(Os::Windows, &e), want);
}

#[test]
fn settings_path_is_under_config_dir_and_honours_xdg() {
    assert_eq!(
        paths::settings_path_for(Os::Linux, &env("/h/u")),
        PathBuf::from("/h/u/.config/romhop/settings.ini")
    );
    let mut e = env("/h/u");
    e.xdg_config_home = Some(OsString::from("/x/cfg"));
    assert_eq!(
        paths::settings_path_for(Os::Linux, &e),
        PathBuf::from("/x/cfg/romhop/settings.ini")
    );
}

#[test]
fn process_accessors_use_current_platform_names() {
    assert!(paths::config_dir().ends_with("romhop"));
    assert_eq!(paths::settings_path(), paths::config_dir().join("settings.ini"));
    assert_eq!(
        paths::mapping_cache_path(),
        paths::data_dir().join("mapping_cache.json")
    );
    assert_eq!(
        paths::platform_names_path(),
        paths::data_dir().join("platform_names.json")
    );
}

#[test]
fn cache_dir_follows_xdg_cache_home_then_dot_cache() {
    let mut e = env("/h/u");
    assert_eq!(paths::cache_dir_for(Os::Linux, &e), PathBuf::from("/h/u/.cache/romhop"));
    e.xdg_cache_home = Some(OsString::from("/x/cache"));
    assert_eq!(paths::cache_dir_for(Os::Linux, &e), PathBuf::from("/x/cache/romhop"));
}

#[test]
fn windows_cache_dir_sits_under_the_doubled_app_dir() {
    let mut e = env("C:/Users/u");
    e.local_app_data = Some(OsString::from("C:/L"));
    assert_eq!(
        paths::cache_dir_for(Os::Windows, &e),
        PathBuf::from("C:/L/romhop/romhop/Cache")
    );
}

#[test]
fn cache_and_data_files_stay_where_installs_have_them() {
    let mut e = env("/h/u");
    assert_eq!(
        paths::thumbs_dir_for(Os::Linux, &e),
        PathBuf::from("/h/u/.cache/romhop/thumbs")
    );
    e.local_app_data = Some(OsString::from("C:/L"));
    assert_eq!(
        paths::thumbs_dir_for(Os::Windows, &e),
        PathBuf::from("C:/L/romhop/thumbs")
    );

    let cache = PathBuf::from("/c");
    assert_eq!(paths::covers_dir(&cache), PathBuf::from("/c/covers"));
    assert_eq!(paths::library_cache_path(&cache), PathBuf::from("/c/library.json"));
    let map = PathBuf::from("/d/mapping_cache.json");
    assert_eq!(
        paths::download_queue_path(&map),
        PathBuf::from("/d/download_queue.json")
    );
    assert_eq!(
        paths::upload_session_path(&map),
        PathBuf::from("/d/upload_session.json")
    );
}

#[test]
fn log_dir_follows_platformdirs_user_log_dir() {
    use romhop_core::paths::{Env, Os, log_dir_for};
    let mut env = Env {
        home: "/home/u".into(),
        ..Default::default()
    };
    assert_eq!(
        log_dir_for(Os::Linux, &env),
        std::path::Path::new("/home/u/.local/state/romhop/log")
    );
    env.xdg_state_home = Some("/state".into());
    assert_eq!(log_dir_for(Os::Linux, &env), std::path::Path::new("/state/romhop/log"));
    env.local_app_data = Some("/local".into());
    assert_eq!(
        log_dir_for(Os::Windows, &env),
        std::path::Path::new("/local/romhop/romhop/Logs")
    );
}
