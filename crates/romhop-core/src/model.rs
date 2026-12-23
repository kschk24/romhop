use std::collections::BTreeMap;
use std::io::Read;

/// Map of user overrides, key -> value (`platform_overrides`: RomM slug -> ES-DE dir;
/// `core_overrides`: RetroArch core folder -> ES-DE dir). Sorted so ini output is stable.
pub type Overrides = BTreeMap<String, String>;

/// One RomM rom as returned by `/api/roms` (list endpoint). Mirrors Python `romm_client.Rom`.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rom {
    pub id: i64,
    pub name: String,
    pub platform_slug: String,
    pub fs_name: String,
    pub fs_name_no_ext: String,
    pub file_names: Vec<String>,
    pub has_multiple_files: bool,
    pub url_cover: Option<String>,
    pub platform_name: Option<String>,
    pub regions: Vec<String>,
    pub languages: Vec<String>,
    pub tags: Vec<String>,
    pub revision: Option<String>,
    pub screenshots: Vec<String>,
    /// RomM `created_at` (ISO 8601): "Recently added" sort key.
    pub created_at: Option<String>,
    /// RomM `fs_size_bytes`: "File size" sort key.
    pub fs_size_bytes: Option<u64>,
    /// Year of `metadatum.first_release_date` (ms epoch): "Release year" sort key.
    pub release_year: Option<i32>,
    /// RomM `missing_from_fs`: the record exists but the file is gone server-side, so a re-download fails.
    pub missing_from_fs: bool,
}

impl Rom {
    /// A re-download is possible. Removing the local copy of a rom that is not on the server loses it for good.
    pub fn on_server(&self) -> bool {
        !self.missing_from_fs
    }
}

/// Streaming body of a rom download. Pure transport: caller owns progress/cancel/throttle.
pub struct RomStream {
    /// Content-Length if the server sent it.
    pub total: Option<u64>,
    pub reader: Box<dyn Read + Send>,
}

/// "1 file", "2 files". Only for nouns with a plain "s" plural.
pub fn counted(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}
