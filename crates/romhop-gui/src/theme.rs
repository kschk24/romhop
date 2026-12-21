//! Theme tokens (spec §7): bundled dark ("default") + light, auto-follow the system scheme unless
//! `Settings.theme_mode` forces "light"/"dark". Ported from Python themes/*/tokens.json.
use gpui::{App, Global, Rgba, WindowAppearance, rgb};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub bg: Rgba,
    pub panel: Rgba,
    pub accent: Rgba,
    pub text: Rgba,
    pub text_dim: Rgba,
    pub border: Rgba,
    pub ok: Rgba,
    pub warn: Rgba,
    pub error: Rgba,
    pub radius: f32,
    pub font_size: f32,
}

impl Global for Theme {}

impl Theme {
    pub fn dark() -> Self {
        todo!("seam: Theme::dark {:?}", rgb(0))
    }
    pub fn light() -> Self {
        todo!("seam: Theme::light")
    }
    /// `mode` = "light" | "dark" | "system" (anything else = system); system Light/VibrantLight -> light, else dark.
    pub fn resolve(mode: &str, system: WindowAppearance) -> Self {
        todo!("seam: Theme::resolve {mode} {system:?}")
    }
}

/// The active theme (set as a global by the shell).
pub fn theme(cx: &App) -> Theme {
    *cx.global::<Theme>()
}
