//! ES-DE settings detection (TASK-072.18).
use std::path::{Path, PathBuf};

/// ROMs folder from ES-DE's `es_settings.xml` under the real home dir. `None` = no ES-DE install found.
pub fn detect_rom_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    detect_rom_dir_in(&home)
}

/// Testable form. Reads `<home>/ES-DE/settings/es_settings.xml` (legacy `<home>/.emulationstation/es_settings.xml`
/// as fallback) and returns its `ROMDirectory` value. Empty value -> `<home>/ROMs`; `%ESPATH%` and `~` expanded.
/// An ES-DE install without the key -> `<home>/ES-DE/ROMs`. No install at all -> `None`.
pub fn detect_rom_dir_in(home: &Path) -> Option<PathBuf> {
    let esde = home.join("ES-DE");
    let candidates = [
        esde.join("settings").join("es_settings.xml"),
        home.join(".emulationstation").join("es_settings.xml"),
    ];
    for file in &candidates {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        return Some(match rom_directory_value(&text) {
            None => esde.join("ROMs"),
            Some(v) if v.trim().is_empty() => home.join("ROMs"),
            Some(v) => expand(v.trim(), home, &esde),
        });
    }
    esde.is_dir().then(|| esde.join("ROMs"))
}

/// Value of `<string name="ROMDirectory" value="..."/>` (attribute order and quote style tolerated).
fn rom_directory_value(xml: &str) -> Option<String> {
    for tag in xml.split('<').skip(1) {
        let tag = tag.split('>').next().unwrap_or("");
        if !tag.trim_start().starts_with("string") {
            continue;
        }
        if attr(tag, "name").as_deref() == Some("ROMDirectory") {
            return Some(unescape(&attr(tag, "value").unwrap_or_default()));
        }
    }
    None
}

fn attr(tag: &str, key: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(i) = rest.find(key) {
        let before_ok = rest[..i].chars().next_back().is_none_or(char::is_whitespace);
        let after = rest[i + key.len()..].trim_start();
        if before_ok && let Some(after) = after.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let body = &after[1..];
            return body.find(quote).map(|end| body[..end].to_string());
        }
        rest = &rest[i + key.len()..];
    }
    None
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// `%ESPATH%` -> ES-DE data dir, leading `~` -> home.
fn expand(value: &str, home: &Path, esde: &Path) -> PathBuf {
    let value = value.replace("%ESPATH%", &esde.to_string_lossy());
    match value.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(value),
    }
}
