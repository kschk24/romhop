use crate::model::Overrides;

/// RomM slug -> ES-DE system dir: user override > DEFAULT_PLATFORM_OVERRIDES (atari-st->atarist, ngc->gc, ...) > identity.
pub fn esde_system_for_slug(slug: &str, overrides: &Overrides) -> String { todo!("platform-map") }
/// RetroArch core folder -> ES-DE system (override first, then built-in table), None if unknown.
pub fn system_for_core(core: &str, overrides: &Overrides) -> Option<String> { todo!("platform-map") }
