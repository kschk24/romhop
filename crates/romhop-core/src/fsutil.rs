//! Small filesystem/JSON helpers shared by the cache writers and the path-safety code.
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::ser::{Formatter, PrettyFormatter};

use crate::error::{Error, Result};

/// Last path component, splitting on both `/` and `\` (names may come from Windows-made archives or playlists).
pub(crate) fn base_name(s: &str) -> &str {
    s.rsplit(['/', '\\']).next().unwrap_or(s)
}

/// True if `name` is usable as exactly one path component, so joining it cannot leave the parent folder.
/// Names from the RomM server MUST pass this before they become part of a local path.
pub(crate) fn safe_component(name: &str) -> bool {
    // `:` names a drive or data stream on Windows, but is a legal file name character on Linux.
    let colon = cfg!(windows) && name.contains(':');
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0']) && !colon
}

/// The temp file [`write_atomic`] writes before renaming it to `path`.
pub(crate) fn tmp_path(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    PathBuf::from(tmp)
}

/// Make a rename in `dir` survive a power loss. Best effort; only Unix can sync a folder.
pub(crate) fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    let _ = std::fs::File::open(dir).and_then(|d| d.sync_all());
    #[cfg(not(unix))]
    let _ = dir;
}

/// Write `bytes` to `<path>.tmp` in the same dir, then rename over `path`, so a crash never leaves a torn file.
/// Both are synced, so a power loss does not either. A failure removes the temp file again (best effort).
/// Creates missing parent dirs.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    replace_file(path, bytes, true)?;
    if let Some(parent) = path.parent() {
        sync_dir(parent);
    }
    Ok(())
}

/// [`write_atomic`] without any sync, for a file whose loss costs little and which the UI thread writes: a sync
/// can take long, and it waits for it. After a power loss the file may be empty or cut off.
pub(crate) fn write_atomic_unsynced(path: &Path, bytes: &[u8]) -> Result<()> {
    replace_file(path, bytes, false)
}

fn replace_file(path: &Path, bytes: &[u8], sync: bool) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    let tmp = tmp_path(path);
    let written = std::fs::File::create(&tmp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            // Before the rename: else a power loss can leave the new name with nothing in it.
            if sync { file.sync_all() } else { Ok(()) }
        })
        .map_err(|e| Error::io(&tmp, e))
        .and_then(|()| std::fs::rename(&tmp, path).map_err(|e| Error::io(path, e)));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// Pretty-printer that escapes every non-ASCII char as `\uXXXX`, surrogate pairs above the BMP included.
/// Its output MUST match Python `json.dumps(..., indent=2)` (`ensure_ascii=True`).
/// Files stay readable by Python whatever its default text encoding is (cp1252 on Windows).
struct AsciiFormatter<F>(F);

impl<F: Formatter> Formatter for AsciiFormatter<F> {
    fn begin_array<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.0.begin_array(w)
    }
    fn end_array<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.0.end_array(w)
    }
    fn begin_array_value<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        self.0.begin_array_value(w, first)
    }
    fn end_array_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.0.end_array_value(w)
    }
    fn begin_object<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.0.begin_object(w)
    }
    fn end_object<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.0.end_object(w)
    }
    fn begin_object_key<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        self.0.begin_object_key(w, first)
    }
    fn begin_object_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.0.begin_object_value(w)
    }
    fn end_object_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.0.end_object_value(w)
    }

    fn write_string_fragment<W: ?Sized + io::Write>(&mut self, w: &mut W, fragment: &str) -> io::Result<()> {
        let mut start = 0;
        for (i, c) in fragment.char_indices() {
            if c.is_ascii() {
                continue;
            }
            w.write_all(&fragment.as_bytes()[start..i])?;
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                write!(w, "\\u{unit:04x}")?;
            }
            start = i + c.len_utf8();
        }
        w.write_all(&fragment.as_bytes()[start..])
    }
}

/// Python's default `json.dumps` layout: one line, `", "` between items and `": "` after keys.
struct PythonCompactFormatter;

impl Formatter for PythonCompactFormatter {
    fn begin_array_value<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        if first { Ok(()) } else { w.write_all(b", ") }
    }
    fn begin_object_key<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        if first { Ok(()) } else { w.write_all(b", ") }
    }
    fn begin_object_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> {
        w.write_all(b": ")
    }
}

fn to_json_with<T: Serialize, F: Formatter>(value: &T, formatter: F) -> Result<String> {
    let mut buf = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, AsciiFormatter(formatter));
    value.serialize(&mut ser)?;
    Ok(String::from_utf8(buf).expect("formatter emits ASCII"))
}

/// `json.dumps(value, indent=2)`-compatible text (ASCII only).
pub(crate) fn to_json_ascii_pretty<T: Serialize>(value: &T) -> Result<String> {
    to_json_with(value, PrettyFormatter::with_indent(b"  "))
}

/// `json.dumps(value)`-compatible text (ASCII only, Python's default separators, no indent).
pub(crate) fn to_json_ascii_compact<T: Serialize>(value: &T) -> Result<String> {
    to_json_with(value, PythonCompactFormatter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_matches_python_json_dumps_layout() {
        let v = serde_json::json!({"a": [1, "é"], "b": true});
        assert_eq!(to_json_ascii_compact(&v).unwrap(), r#"{"a": [1, "\u00e9"], "b": true}"#);
    }

    #[test]
    fn escapes_non_ascii_like_python() {
        let v = vec!["Pokémon 🎮", "plain"];
        assert_eq!(
            to_json_ascii_pretty(&v).unwrap(),
            "[\n  \"Pok\\u00e9mon \\ud83c\\udfae\",\n  \"plain\"\n]"
        );
    }

    #[test]
    fn failed_atomic_write_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        // A directory in the way: the temp file is written, the rename over it fails.
        let target = dir.path().join("taken");
        std::fs::create_dir(&target).unwrap();
        let err = write_atomic(&target, b"data").unwrap_err();
        assert!(matches!(&err, Error::Io { path, .. } if *path == target), "{err:?}");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn base_name_splits_both_separators() {
        assert_eq!(base_name("a/b\\c.bin"), "c.bin");
        assert_eq!(base_name("x.bin"), "x.bin");
    }
}

#[cfg(test)]
mod safe_component_tests {
    use super::safe_component;

    #[test]
    fn accepts_ordinary_names() {
        for good in ["Sonic (USA).md", "..hidden", "Game [!].srm", "genesis"] {
            assert!(safe_component(good), "{good:?}");
        }
    }

    #[test]
    fn rejects_empty_dots_separators_and_nul() {
        for bad in ["", ".", "..", "a/b", "a\\b", "/etc", "a\0b"] {
            assert!(!safe_component(bad), "{bad:?}");
        }
    }

    #[test]
    fn colon_is_unsafe_only_on_windows() {
        assert_eq!(safe_component("Zelda: DX.gbc"), !cfg!(windows));
    }
}
