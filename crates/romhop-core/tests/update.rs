//! Self-updater: GitHub Releases feed served by a local tiny_http, installers are shell scripts.
#![cfg(unix)]
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use romhop_core::update::Updater;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const ASSET: &str = "romhop-installer-0.3.0-x86_64.AppImage";

type Routes = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// Serves `routes` by path (query ignored); anything else is 404.
fn serve() -> (String, Routes) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let routes: Routes = Arc::default();
    let table = routes.clone();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let path = req.url().split('?').next().unwrap().to_owned();
            let _ = match table.lock().unwrap().get(&path) {
                Some(body) => req.respond(tiny_http::Response::from_data(body.clone())),
                None => req.respond(tiny_http::Response::empty(404)),
            };
        }
    });
    (base, routes)
}

struct Rig {
    dir: TempDir,
    base: String,
    routes: Routes,
}

impl Rig {
    fn new() -> Self {
        let (base, routes) = serve();
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("install")).unwrap();
        Self { dir, base, routes }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// An installed copy: the running exe sits in the install folder.
    fn updater(&self, current: &str) -> Updater {
        let install = self.path("install");
        Updater::new(
            &self.base,
            current,
            install.clone(),
            install.join("romhop"),
            self.path("cache"),
        )
    }

    fn put(&self, path: &str, body: impl Into<Vec<u8>>) {
        self.routes.lock().unwrap().insert(path.into(), body.into());
    }

    fn release(&self, tag: &str) -> serde_json::Value {
        serde_json::json!({
            "tag_name": tag,
            "prerelease": tag.contains('-'),
            "draft": false,
            "html_url": format!("https://example.invalid/{tag}"),
            "assets": [
                {"name": ASSET, "browser_download_url": format!("{}/asset", self.base)},
                {"name": "SHA256SUMS", "browser_download_url": format!("{}/sums", self.base)},
            ],
        })
    }

    /// Publishes `tag` whose installer is `script`, with a matching checksum file.
    fn publish(&self, tag: &str, script: &str) {
        self.put("/releases/latest", self.release(tag).to_string());
        self.put("/asset", script);
        self.put("/sums", format!("{}  {ASSET}\n", hex(script.as_bytes())));
    }

    /// Installer that appends a line to `marker` and exits with `code`.
    fn script(&self, code: i32) -> String {
        format!(
            "#!/bin/sh\necho ran >> '{}'\nexit {code}\n",
            self.path("marker").display()
        )
    }

    fn staged_files(&self) -> Vec<String> {
        fs::read_dir(self.path("cache/update"))
            .map(|d| d.map(|e| e.unwrap().file_name().into_string().unwrap()).collect())
            .unwrap_or_default()
    }
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn found(u: &Updater, prereleases: bool) -> Option<String> {
    u.check(prereleases).unwrap().map(|r| r.version)
}

fn no_progress() -> impl FnMut(u64, Option<u64>) {
    |_, _| {}
}

#[test]
fn finds_a_newer_stable_release_only() {
    let rig = Rig::new();
    rig.publish("v0.3.0", "x");
    assert_eq!(found(&rig.updater("0.2.0"), false), Some("0.3.0".into()));
    assert_eq!(found(&rig.updater("0.3.0"), false), None);
    assert_eq!(found(&rig.updater("0.4.0"), false), None);
}

#[test]
fn prereleases_only_when_asked_and_betas_sort_by_number() {
    let rig = Rig::new();
    rig.publish("v0.2.0", "x");
    let list = serde_json::json!([
        rig.release("v0.3.0-beta.2"),
        rig.release("v0.3.0-beta.10"),
        rig.release("v0.2.0"),
        rig.release("not-a-version"),
    ]);
    rig.put("/releases", list.to_string());
    let u = rig.updater("0.2.0");
    assert_eq!(found(&u, false), None);
    let r = u.check(true).unwrap().unwrap();
    assert_eq!(r.version, "0.3.0-beta.10");
    assert!(r.prerelease);
    assert_eq!(
        found(&rig.updater("0.3.0"), true),
        None,
        "a beta is older than its stable"
    );
}

#[test]
fn no_release_published_is_up_to_date_but_server_errors_are_reported() {
    let rig = Rig::new();
    assert_eq!(found(&rig.updater("0.2.0"), false), None);
    rig.put("/releases/latest", "not json");
    assert!(rig.updater("0.2.0").check(false).is_err());
}

#[test]
fn a_release_without_an_installer_for_this_system_is_ignored() {
    let rig = Rig::new();
    let mut release = rig.release("v0.3.0");
    release["assets"] = serde_json::json!([]);
    rig.put("/releases/latest", release.to_string());
    assert_eq!(found(&rig.updater("0.2.0"), false), None);
}

#[test]
fn does_nothing_for_a_development_build() {
    let rig = Rig::new();
    rig.publish("v0.3.0", "x");
    let u = Updater::new(
        &rig.base,
        "0.2.0",
        rig.path("install"),
        rig.path("target/debug/romhop"),
        rig.path("cache"),
    );
    assert_eq!(found(&u, false), None);
}

#[test]
fn does_nothing_when_the_install_folder_is_read_only() {
    let rig = Rig::new();
    rig.publish("v0.3.0", "x");
    let install = rig.path("install");
    fs::set_permissions(&install, fs::Permissions::from_mode(0o555)).unwrap();
    let got = found(&rig.updater("0.2.0"), false);
    fs::set_permissions(&install, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(got, None);
}

#[test]
fn download_stages_the_installer_and_install_runs_it_once() {
    let rig = Rig::new();
    let script = rig.script(0);
    rig.publish("v0.3.0", &script);
    let u = rig.updater("0.2.0");
    u.check(false).unwrap();
    let mut last = 0;
    u.download("0.3.0", &mut |done, _| last = done).unwrap();
    assert_eq!(last, script.len() as u64);
    assert_eq!(rig.staged_files(), [ASSET]);
    assert!(!rig.path("marker").exists(), "download must not install");
    assert!(u.install_staged().unwrap());
    assert!(!u.install_staged().unwrap(), "nothing left to install");
    assert_eq!(fs::read_to_string(rig.path("marker")).unwrap(), "ran\n");
    assert!(rig.staged_files().is_empty());
}

#[test]
fn refuses_a_release_without_usable_checksums() {
    let rig = Rig::new();
    let script = rig.script(0);
    for sums in [
        None,
        Some(format!("{}  other-file\n", hex(script.as_bytes()))),
        Some(format!("{}  {ASSET}\n", hex(b"else"))),
    ] {
        rig.publish("v0.3.0", &script);
        match sums {
            Some(s) => rig.put("/sums", s),
            None => {
                rig.routes.lock().unwrap().remove("/sums");
            }
        }
        let u = rig.updater("0.2.0");
        u.check(false).unwrap();
        assert!(u.download("0.3.0", &mut no_progress()).is_err());
        assert!(rig.staged_files().is_empty(), "no leftovers");
        assert!(!u.install_staged().unwrap());
    }
    let mut release = rig.release("v0.3.0");
    release["assets"].as_array_mut().unwrap().truncate(1);
    rig.put("/releases/latest", release.to_string());
    let u = rig.updater("0.2.0");
    u.check(false).unwrap();
    assert!(u.download("0.3.0", &mut no_progress()).is_err());
}

#[test]
fn an_installer_changed_after_download_is_not_run() {
    let rig = Rig::new();
    rig.publish("v0.3.0", &rig.script(0));
    let u = rig.updater("0.2.0");
    u.check(false).unwrap();
    u.download("0.3.0", &mut no_progress()).unwrap();
    fs::write(
        rig.path("cache/update").join(ASSET),
        format!("{}# tampered\n", rig.script(0)),
    )
    .unwrap();
    assert!(u.install_staged().is_err());
    assert!(!rig.path("marker").exists());
}

#[test]
fn a_failing_installer_is_an_error() {
    let rig = Rig::new();
    rig.publish("v0.3.0", &rig.script(3));
    let u = rig.updater("0.2.0");
    u.check(false).unwrap();
    u.download("0.3.0", &mut no_progress()).unwrap();
    let err = u.restart().unwrap_err().to_string();
    assert!(err.contains('3'), "{err}");
}

fn wait_for(path: &Path) -> String {
    let start = Instant::now();
    loop {
        match fs::read_to_string(path) {
            Ok(s) if s.ends_with('\n') => return s,
            _ => assert!(
                start.elapsed() < Duration::from_secs(5),
                "{} never written",
                path.display()
            ),
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn restart_installs_then_reopens_the_app_after_the_old_process_exits() {
    let rig = Rig::new();
    rig.publish("v0.3.0", &rig.script(0));
    let launched = rig.path("launched");
    let launcher = rig.path("install/romhop");
    fs::write(
        &launcher,
        format!("#!/bin/sh\necho \"$@\" > '{}'\n", launched.display()),
    )
    .unwrap();
    fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();

    let mut old = Command::new("sleep").arg("0.5").spawn().unwrap();
    let pid = old.id();
    let u = rig.updater("0.2.0").waiting_for(pid);
    u.check(false).unwrap();
    u.download("0.3.0", &mut no_progress()).unwrap();
    u.restart().unwrap();
    assert!(rig.path("marker").exists());
    assert!(!launched.exists(), "old process still runs");
    old.wait().unwrap();
    assert_eq!(wait_for(&launched), "gui\n");
}

#[test]
fn restart_without_a_downloaded_installer_is_an_error() {
    assert!(Rig::new().updater("0.2.0").restart().is_err());
}
