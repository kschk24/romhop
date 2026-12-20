use crate::model::Overrides;

/// RomM/IGDB platform slug -> ES-DE system dir, for the systems where the two
/// conventions disagree. Ported from Python `platform_map.DEFAULT_PLATFORM_OVERRIDES`.
/// Slugs that already equal their ES-DE dir need no entry. Two RomM slugs merge
/// platforms ES-DE splits (genesis-slash-megadrive, turbografx-16-slash-pc-engine-cd)
/// and are left out: pick a side with `config set-platform`.
/// Sorted by slug so lookups can binary-search.
pub(crate) const DEFAULT_PLATFORM_OVERRIDES: &[(&str, &str)] = &[
    ("3ds", "n3ds"),
    ("64dd", "n64dd"),
    ("acorn-archimedes", "archimedes"),
    ("acorn-electron", "electron"),
    ("acpc", "amstradcpc"),
    ("amiga-cd32", "amigacd32"),
    ("amstrad-gx4000", "gx4000"),
    ("apple-iigs", "apple2gs"),
    ("appleii", "apple2"),
    ("astrocade", "astrocde"),
    ("atari-jaguar-cd", "atarijaguarcd"),
    ("atari-st", "atarist"),
    ("c-plus-4", "plus4"),
    ("commodore-cdtv", "cdtv"),
    ("dc", "dreamcast"),
    ("dragon-32-slash-64", "dragon32"),
    ("epoch-super-cassette-vision", "scv"),
    ("fairchild-channel-f", "channelf"),
    ("fm-7", "fm7"),
    ("fm-towns", "fmtowns"),
    ("g-and-w", "gameandwatch"),
    ("handheld-electronic-lcd", "lcdgames"),
    ("jaguar", "atarijaguar"),
    ("lynx", "atarilynx"),
    ("mega-duck-slash-cougar-boy", "megaduck"),
    ("neo-geo-cd", "neogeocd"),
    ("neo-geo-pocket", "ngp"),
    ("neo-geo-pocket-color", "ngpc"),
    ("neogeoaes", "neogeo"),
    ("neogeomvs", "neogeo"),
    ("ngc", "gc"),
    ("palm-os", "palm"),
    ("pc-8800-series", "pc88"),
    ("pc-9800-series", "pc98"),
    ("pc-fx", "pcfx"),
    ("philips-cd-i", "cdimono1"),
    ("pokemon-mini", "pokemini"),
    ("sega-cd", "segacd"),
    ("sega32", "sega32x"),
    ("sfam", "sfc"),
    ("sg1000", "sg-1000"),
    ("sharp-x68000", "x68000"),
    ("sinclair-zx81", "zx81"),
    ("sms", "mastersystem"),
    ("super-acan", "supracan"),
    ("ti-99", "ti99"),
    ("turbografx16--1", "tg16"),
    ("vic-20", "vic20"),
    ("watara-slash-quickshot-supervision", "supervision"),
    ("win", "windows"),
    ("wonderswan-color", "wonderswancolor"),
    ("zxs", "zxspectrum"),
];

/// RetroArch core folder name -> ES-DE system dir. Used to disambiguate a save's
/// platform when its basename collides across systems. Extend via `config set-core`.
const CORE_TO_SYSTEM: &[(&str, &str)] = &[
    ("Beetle PSX HW", "psx"),
    ("Beetle Saturn", "saturn"),
    ("Genesis Plus GX", "genesis"),
    ("Mednafen PCE", "pcengine"),
    ("Mupen64Plus-Next", "n64"),
    ("Nestopia", "nes"),
    ("PCSX-ReARMed", "psx"),
    ("Sega - Saturn (Beetle Saturn)", "saturn"),
    ("Snes9x", "snes"),
    ("mGBA", "gba"),
];

fn lookup(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| table[i].1)
}

/// RomM slug -> ES-DE system dir: user override > DEFAULT_PLATFORM_OVERRIDES (atari-st->atarist, ngc->gc, ...) > identity.
pub fn esde_system_for_slug(slug: &str, overrides: &Overrides) -> String {
    if let Some(v) = overrides.get(slug) {
        return v.clone();
    }
    match lookup(DEFAULT_PLATFORM_OVERRIDES, slug) {
        Some(v) => v.to_string(),
        None => slug.to_string(),
    }
}

/// RetroArch core folder -> ES-DE system (override first, then built-in table), None if unknown.
pub fn system_for_core(core: &str, overrides: &Overrides) -> Option<String> {
    if let Some(v) = overrides.get(core) {
        return Some(v.clone());
    }
    lookup(CORE_TO_SYSTEM, core).map(str::to_string)
}
