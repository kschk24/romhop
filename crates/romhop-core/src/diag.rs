//! Diagnostic log (port of `logging_setup.py`): always on at INFO into a rotating file, DEBUG with the
//! `debug_logging` setting or `-v`, stderr only with `-v`. Every line is redacted before it is written.
//! Other crates log through the `log` macros; their messages below WARN are dropped.
use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};

use log::{Level, LevelFilter, Log, Metadata, Record};
use zip::write::SimpleFileOptions;

use crate::config::Settings;
use crate::error::{Error, Result};

const FILE_NAME: &str = "romhop.log";
const MAX_BYTES: u64 = 1024 * 1024;
const BACKUPS: u32 = 5;

/// Values that must never reach a log line. Old ones stay, so a changed token is still redacted.
#[derive(Debug, Default)]
struct Secrets {
    tokens: Vec<String>,
    hosts: Vec<String>,
}

fn secrets() -> MutexGuard<'static, Secrets> {
    static SECRETS: OnceLock<Mutex<Secrets>> = OnceLock::new();
    SECRETS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Redact this server's host and token from now on. Either may be empty.
pub fn register(url: &str, token: &str) {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split('/').next().unwrap_or_default();
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host).trim();
    let guard = &mut *secrets();
    for (list, value) in [(&mut guard.hosts, host), (&mut guard.tokens, token)] {
        if !value.is_empty() && !list.iter().any(|v| v == value) {
            list.push(value.to_owned());
        }
    }
}

/// Token and `Bearer …` -> `***`, RomM host -> `<romm-host>`, `home` -> `~`.
fn redact(text: &str, home: &str) -> String {
    let mut out = text.to_owned();
    let s = secrets();
    for token in &s.tokens {
        out = out.replace(token.as_str(), "***");
    }
    let mut from = 0;
    while let Some(at) = out[from..].find("Bearer ") {
        let start = from + at + "Bearer ".len();
        let end = out[start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ','))
            .map_or(out.len(), |n| start + n);
        out.replace_range(start..end, "***");
        from = start + "***".len();
    }
    for host in &s.hosts {
        out = out.replace(host.as_str(), "<romm-host>");
    }
    if home.len() > 1 {
        // `{:?}` doubles the backslashes of a Windows path.
        out = out.replace(&home.replace('\\', "\\\\"), "~").replace(home, "~");
    }
    out
}

/// `romhop.log` with `BACKUPS` numbered predecessors. The file is closed before it is renamed, which
/// Windows requires.
struct Rotating {
    path: PathBuf,
    file: Option<File>,
    size: u64,
    max: u64,
}

impl Rotating {
    fn new(dir: &Path, max: u64) -> Self {
        Self {
            path: dir.join(FILE_NAME),
            file: None,
            size: 0,
            max,
        }
    }

    fn numbered(&self, n: u32) -> PathBuf {
        self.path.with_file_name(format!("{FILE_NAME}.{n}"))
    }

    fn write(&mut self, line: &str) -> std::io::Result<()> {
        if self.file.is_none() {
            self.open()?;
        }
        if self.size > 0 && self.size + line.len() as u64 > self.max {
            self.file = None;
            for n in (1..BACKUPS).rev() {
                let _ = fs::rename(self.numbered(n), self.numbered(n + 1));
            }
            // Fails while another romhop process holds the file (Windows): keep appending then.
            let _ = fs::rename(&self.path, self.numbered(1));
            self.open()?;
        }
        if let Some(file) = &mut self.file {
            file.write_all(line.as_bytes())?;
            self.size += line.len() as u64;
        }
        Ok(())
    }

    fn open(&mut self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(&self.path)?;
        self.size = file.metadata()?.len();
        self.file = Some(file);
        Ok(())
    }
}

struct Logger {
    file: Mutex<Rotating>,
    home: String,
    verbose: AtomicBool,
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.target().starts_with("romhop") || metadata.level() <= Level::Warn
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} {} {}: {}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S,%3f"),
            record.level(),
            record.target(),
            record.args()
        );
        let line = redact(&line, &self.home);
        // A log that cannot be written must not stop the app.
        let _ = self.file.lock().unwrap_or_else(|e| e.into_inner()).write(&line);
        if self.verbose.load(Ordering::Relaxed) {
            let _ = std::io::stderr().write_all(line.as_bytes());
        }
    }

    fn flush(&self) {}
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

/// Install the logger for this process. Later calls only change `verbose` and the level.
pub fn init(log_dir: &Path, settings: &Settings, verbose: bool) {
    let logger = LOGGER.get_or_init(|| Logger {
        file: Mutex::new(Rotating::new(log_dir, MAX_BYTES)),
        home: std::env::home_dir()
            .map(|h| h.to_string_lossy().into_owned())
            .unwrap_or_default(),
        verbose: AtomicBool::new(false),
    });
    logger.verbose.store(verbose, Ordering::Relaxed);
    // Errs on a second call: the first logger stays.
    let _ = log::set_logger(logger);
    apply_settings(settings);
}

/// Follow a saved `debug_logging` / `romm_url` at once.
pub fn apply_settings(settings: &Settings) {
    register(&settings.romm_url, "");
    let verbose = LOGGER.get().is_some_and(|l| l.verbose.load(Ordering::Relaxed));
    log::set_max_level(if settings.debug_logging || verbose {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    });
}

/// Zip the current and rotated log files to `dest`.
pub fn export_logs(log_dir: &Path, dest: &Path) -> Result<()> {
    let zip_err = |e: zip::result::ZipError| Error::Config(format!("export logs: {e}"));
    let names = std::iter::once(FILE_NAME.to_owned()).chain((1..=BACKUPS).map(|n| format!("{FILE_NAME}.{n}")));
    let mut zip = zip::ZipWriter::new(File::create(dest).map_err(|e| Error::io(dest, e))?);
    for name in names {
        let path = log_dir.join(&name);
        if !path.is_file() {
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| Error::io(&path, e))?;
        zip.start_file(name, SimpleFileOptions::default()).map_err(zip_err)?;
        zip.write_all(&bytes).map_err(|e| Error::io(dest, e))?;
    }
    zip.finish().map_err(zip_err)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_token_bearer_host_and_home() {
        register("https://user@romm.lan:8080/base", "s3cret");
        let line = redact(
            r#"GET https://romm.lan:8080/api token=s3cret "Bearer other" /home/me/roms"#,
            "/home/me",
        );
        assert_eq!(line, r#"GET https://<romm-host>/api token=*** "Bearer ***" ~/roms"#);
        assert_eq!(redact(r"C:\\Users\\me\\roms", r"C:\Users\me"), r"~\\roms");
    }

    #[test]
    fn rotates_by_size_and_keeps_five_backups() {
        let dir = tempfile::tempdir().unwrap();
        let mut log = Rotating::new(dir.path(), 10);
        for n in 0..8 {
            log.write(&format!("line {n}\n")).unwrap();
        }
        let read = |name: &str| fs::read_to_string(dir.path().join(name)).unwrap();
        assert_eq!(read("romhop.log"), "line 7\n");
        assert_eq!(read("romhop.log.5"), "line 2\n");
        assert!(!dir.path().join("romhop.log.6").exists());

        let dest = dir.path().join("out.zip");
        export_logs(dir.path(), &dest).unwrap();
        let zip = zip::ZipArchive::new(File::open(dest).unwrap()).unwrap();
        assert_eq!(zip.len(), 6);
    }
}
