use std::collections::BTreeMap;
use std::io::Read;

/// Map of user overrides, key -> value (`platform_overrides`: RomM slug -> ES-DE dir;
/// `core_overrides`: RetroArch core folder -> ES-DE dir). Sorted so ini output is stable.
pub type Overrides = BTreeMap<String, String>;

/// One RomM rom as returned by `/api/roms` (list endpoint). Mirrors Python `romm_client.Rom`.
#[derive(Debug, Clone, Default, PartialEq)]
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
}

/// Streaming body of a rom download. Pure transport: caller owns progress/cancel/throttle.
pub struct RomStream {
    /// Content-Length if the server sent it.
    pub total: Option<u64>,
    pub reader: Box<dyn Read + Send>,
}
