//! Self-updater for installed copies: GitHub Releases feed, verified download, apply.
//! Linux waits for the installer and then exits. Windows cannot replace a running program: there the
//! installer waits for the app to exit, and reopens it if asked to.
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use semver::Version;
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::fsutil::safe_component;

const RELEASES_API: &str = "https://api.github.com/repos/kschk24/romhop";
const SUMS_ASSET: &str = "SHA256SUMS";
const CHUNK: usize = 64 * 1024;

/// A newer release with an installer for this system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub prerelease: bool,
    pub notes_url: String,
    asset_name: String,
    asset_url: String,
    sums_url: Option<String>,
}

/// A verified installer waiting to run.
struct Staged {
    path: PathBuf,
    sha256: String,
}

pub struct Updater {
    api: String,
    current: String,
    /// The per-user folder the installer writes to.
    install_dir: PathBuf,
    /// The running program; only one inside `install_dir` updates itself.
    exe: PathBuf,
    cache_dir: PathBuf,
    /// The process a restart waits for.
    pid: u32,
    found: Mutex<Option<Release>>,
    staged: Mutex<Option<Staged>>,
}

impl Updater {
    pub fn new(api: &str, current: &str, install_dir: PathBuf, exe: PathBuf, cache_dir: PathBuf) -> Self {
        Self {
            api: api.to_owned(),
            current: current.to_owned(),
            install_dir,
            exe,
            cache_dir,
            pid: std::process::id(),
            found: Mutex::default(),
            staged: Mutex::default(),
        }
    }

    /// The real feed, the installed copy and the running program.
    pub fn from_env(current: &str, cache_dir: PathBuf) -> Self {
        let exe = std::env::current_exe().unwrap_or_default();
        let install_dir = if cfg!(windows) {
            // Users may pick another folder. A development build gets one that does not exist.
            crate::install::windows_install_dir(&exe).map_or_else(|| exe.join("none"), Path::to_owned)
        } else {
            crate::install::install_dir(&std::env::home_dir().unwrap_or_default())
        };
        Self::new(RELEASES_API, current, install_dir, exe, cache_dir)
    }

    /// Restart waits for `pid` instead of this process (tests).
    pub fn waiting_for(mut self, pid: u32) -> Self {
        self.pid = pid;
        self
    }

    /// False for development builds and installs the user cannot write to.
    fn supported(&self) -> bool {
        let resolve = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
        cfg!(any(target_os = "linux", windows))
            && resolve(&self.exe).starts_with(resolve(&self.install_dir))
            && writable(&self.install_dir)
    }

    /// The newest release above the running version; `None` = up to date (or this copy never updates).
    pub fn check(&self, include_prereleases: bool) -> Result<Option<Release>> {
        if !self.supported() {
            return Ok(None);
        }
        let current = Version::parse(&self.current).map_err(|e| failed(format!("version {}: {e}", self.current)))?;
        let path = if include_prereleases {
            "releases"
        } else {
            "releases/latest"
        };
        let body = match self.get_text(&format!("{}/{path}", self.api)) {
            // `/releases/latest` is 404 until a stable release exists.
            Err(Error::Http { status: 404, .. }) if !include_prereleases => return Ok(None),
            other => other?,
        };
        let json: serde_json::Value = serde_json::from_str(&body)?;
        let releases = match json {
            serde_json::Value::Array(list) => list,
            one => vec![one],
        };
        let newest = releases
            .iter()
            .filter(|r| r["draft"] != true && (include_prereleases || r["prerelease"] != true))
            .filter_map(|r| {
                let tag = r["tag_name"].as_str()?;
                let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
                (version > current).then_some((version, r))
            })
            .max_by(|a, b| a.0.cmp(&b.0));
        let release = newest.and_then(|(version, r)| release_from(version, r));
        *lock(&self.found) = release.clone();
        Ok(release)
    }

    /// Stream the installer of the checked release `version` into the cache and verify it.
    /// `progress` gets (bytes done, total).
    pub fn download(&self, version: &str, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<()> {
        let release = lock(&self.found)
            .clone()
            .filter(|r| r.version == version)
            .ok_or_else(|| failed(format!("version {version} was not checked")))?;
        let dir = self.cache_dir.join("update");
        *lock(&self.staged) = None;
        // Leftovers of earlier downloads.
        let _ = fs::remove_dir_all(&dir);
        let name = release.asset_name.as_str();
        if !safe_component(name) {
            return Err(Error::UnsafeName(name.to_owned()));
        }
        let sums_url = release
            .sums_url
            .as_deref()
            .ok_or_else(|| failed("this release has no SHA256SUMS; not installing an unverified file"))?;
        let expected = checksum_for(&self.get_text(sums_url)?, name)
            .ok_or_else(|| failed(format!("no SHA256SUMS entry for {name}")))?;

        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        let part = dir.join(format!("{name}.part"));
        let path = dir.join(name);
        let result = self
            .stream(&release.asset_url, &part, progress)
            .and_then(|digest| match digest == expected {
                true => fs::rename(&part, &path).map_err(|e| Error::io(&path, e)),
                false => Err(failed(format!("SHA-256 mismatch for {name}"))),
            });
        if result.is_err() {
            let _ = fs::remove_file(&part);
        }
        result?;
        *lock(&self.staged) = Some(Staged { path, sha256: expected });
        Ok(())
    }

    /// Run the staged installer; `false` = nothing was staged. Verifies the file again first.
    /// Linux waits for it. On Windows it runs once this process has exited.
    #[cfg(windows)]
    pub fn install_staged(&self) -> Result<bool> {
        self.launch_installer(false)
    }

    /// Install the staged update and reopen the app, once this process has exited. The caller quits.
    #[cfg(windows)]
    pub fn restart(&self) -> Result<()> {
        match self.launch_installer(true)? {
            true => Ok(()),
            false => Err(failed("no downloaded update to install")),
        }
    }

    #[cfg(windows)]
    fn launch_installer(&self, reopen: bool) -> Result<bool> {
        let Some(staged) = lock(&self.staged).take() else {
            return Ok(false);
        };
        verify(&staged)?;
        Command::new(&staged.path)
            .args(windows_installer_args(self.pid, reopen, &self.cache_dir))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| Error::io(&staged.path, e))?;
        log::info!("installer started");
        Ok(true)
    }

    /// Run the staged installer; `false` = nothing was staged. Verifies the file again first.
    /// Linux waits for it. On Windows it runs once this process has exited.
    #[cfg(not(windows))]
    pub fn install_staged(&self) -> Result<bool> {
        let Some(staged) = lock(&self.staged).take() else {
            return Ok(false);
        };
        let result = run_installer(&staged);
        let _ = fs::remove_file(&staged.path);
        match &result {
            Ok(()) => log::info!("update installed"),
            Err(e) => log::warn!("update not installed: {e}"),
        }
        result.map(|()| true)
    }

    /// Install the staged update and reopen the app, once this process has exited. The caller quits.
    #[cfg(not(windows))]
    pub fn restart(&self) -> Result<()> {
        if !self.install_staged()? {
            return Err(failed("no downloaded update to install"));
        }
        // Started too early, the new app would only hand over to this one (single instance) and exit.
        let launcher = self.install_dir.join("romhop");
        Command::new("/bin/sh")
            .args([
                "-c",
                r#"while kill -0 "$1" 2>/dev/null; do sleep 0.2; done; exec "$2" gui"#,
                "sh",
            ])
            .arg(self.pid.to_string())
            .arg(&launcher)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| Error::io(launcher, e))?;
        Ok(())
    }

    fn get_text(&self, url: &str) -> Result<String> {
        let mut response = get(url, Some(Duration::from_secs(30)))?;
        response
            .body_mut()
            .read_to_string()
            .map_err(|e| Error::Network(e.to_string()))
    }

    /// Write `url` to `dest`, returning its SHA-256.
    fn stream(&self, url: &str, dest: &Path, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<String> {
        // No overall limit: a slow line may take long for the whole installer.
        let mut response = get(url, None)?;
        let total = response.body().content_length();
        let mut body = response.body_mut().as_reader();
        let mut file = fs::File::create(dest).map_err(|e| Error::io(dest, e))?;
        let mut hasher = Sha256::new();
        let mut chunk = [0; CHUNK];
        let mut done = 0;
        loop {
            let n = body.read(&mut chunk).map_err(|e| Error::Network(e.to_string()))?;
            if n == 0 {
                break;
            }
            file.write_all(&chunk[..n]).map_err(|e| Error::io(dest, e))?;
            hasher.update(&chunk[..n]);
            done += n as u64;
            progress(done, total);
        }
        Ok(hex(&hasher.finalize()))
    }
}

fn get(url: &str, overall: Option<Duration>) -> Result<ureq::http::Response<ureq::Body>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(overall)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
        .into();
    let response = agent
        .get(url)
        // GitHub rejects requests without a user agent.
        .header("User-Agent", "romhop")
        .call()
        .map_err(|e| Error::Network(e.to_string()))?;
    match response.status().as_u16() {
        200..=299 => Ok(response),
        status => Err(Error::Http {
            status,
            body: String::new(),
        }),
    }
}

fn release_from(version: Version, json: &serde_json::Value) -> Option<Release> {
    let assets = json["assets"].as_array()?;
    let url = |a: &serde_json::Value| a["browser_download_url"].as_str().map(str::to_owned);
    let installer = assets
        .iter()
        .find(|a| a["name"].as_str().is_some_and(|n| is_installer(n, cfg!(windows))))?;
    Some(Release {
        prerelease: json["prerelease"] == true || !version.pre.is_empty(),
        version: version.to_string(),
        notes_url: json["html_url"].as_str().unwrap_or_default().to_owned(),
        asset_name: installer["name"].as_str()?.to_owned(),
        asset_url: url(installer)?,
        sums_url: assets.iter().find(|a| a["name"] == SUMS_ASSET).and_then(url),
    })
}

/// v0.1.4 picks the file by the same rules.
fn is_installer(name: &str, windows: bool) -> bool {
    if windows {
        name.contains("-setup-") && name.ends_with(".exe")
    } else {
        name.ends_with(".AppImage")
    }
}

/// `romhop.iss` reads the last two. With `reopen` the user waits for the app, so the installer shows its progress.
#[cfg(any(windows, test))]
fn windows_installer_args(pid: u32, reopen: bool, cache_dir: &Path) -> Vec<String> {
    vec![
        if reopen { "/SILENT" } else { "/VERYSILENT" }.into(),
        "/NORESTART".into(),
        "/SUPPRESSMSGBOXES".into(),
        format!("/LOG={}", cache_dir.join("update").join("install.log").display()),
        format!("/WAITPID={pid}"),
        format!("/REOPEN={}", u8::from(reopen)),
    ]
}

/// The lowercase digest listed for `name` in `sha256sum` output.
fn checksum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (digest, file) = line.split_once(char::is_whitespace)?;
        (file.trim().trim_start_matches('*') == name).then(|| digest.to_ascii_lowercase())
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn verify(staged: &Staged) -> Result<()> {
    let content = fs::read(&staged.path).map_err(|e| Error::io(&staged.path, e))?;
    if hex(&Sha256::digest(content)) != staged.sha256 {
        return Err(failed("the downloaded installer changed; not running it"));
    }
    Ok(())
}

#[cfg(not(windows))]
fn run_installer(staged: &Staged) -> Result<()> {
    verify(staged)?;
    let path = &staged.path;
    let io = |e| Error::io(path, e);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(io)?;
    }
    let mut tries = 0;
    let status = loop {
        match Command::new(path).stdin(Stdio::null()).status() {
            // A process forked by another thread may still hold the write handle for a moment.
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 50 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            other => break other.map_err(io)?,
        }
    };
    if status.success() {
        Ok(())
    } else {
        Err(failed(format!("the installer failed ({status})")))
    }
}

/// Probe with a real file: permission bits alone miss read-only mounts.
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".write-test-{}", std::process::id()));
    let ok = fs::File::create(&probe).is_ok();
    let _ = fs::remove_file(probe);
    ok
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn failed(message: impl Into<String>) -> Error {
    Error::Update(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_picks_its_own_installer() {
        let (setup, image) = ("romhop-setup-0.3.0.exe", "romhop-installer-0.3.0-x86_64.AppImage");
        assert!(is_installer(setup, true) && !is_installer(image, true));
        assert!(is_installer(image, false) && !is_installer(setup, false));
        assert!(!is_installer("SHA256SUMS", true) && !is_installer("SHA256SUMS", false));
    }

    #[test]
    fn the_windows_installer_waits_and_reopens_only_when_asked() {
        let args = |reopen| windows_installer_args(42, reopen, Path::new("cache")).join(" ");
        // A restart shows the installer's progress; an update on quit stays invisible.
        assert!(args(true).starts_with("/SILENT /NORESTART /SUPPRESSMSGBOXES /LOG="));
        assert!(args(false).starts_with("/VERYSILENT /NORESTART /SUPPRESSMSGBOXES /LOG="));
        assert!(args(true).ends_with("/WAITPID=42 /REOPEN=1"));
        assert!(args(false).ends_with("/WAITPID=42 /REOPEN=0"));
    }
}
