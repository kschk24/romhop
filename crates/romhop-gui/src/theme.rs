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
        Self {
            dark: true,
            bg: rgb(0x1e1f22),
            panel: rgb(0x2b2d31),
            accent: rgb(0x5865f2),
            text: rgb(0xe6e6e6),
            text_dim: rgb(0x9a9a9a),
            border: rgb(0x3a3c42),
            ok: rgb(0x3ba55d),
            warn: rgb(0xfaa61a),
            error: rgb(0xed4245),
            radius: 6.,
            font_size: 13.,
        }
    }
    pub fn light() -> Self {
        Self {
            dark: false,
            bg: rgb(0xf3f3f3),
            panel: rgb(0xffffff),
            accent: rgb(0x5865f2),
            text: rgb(0x1e1f22),
            text_dim: rgb(0x5a5a5a),
            border: rgb(0xd0d0d0),
            ok: rgb(0x2d8a4e),
            warn: rgb(0xc77c02),
            error: rgb(0xd83c3e),
            ..Self::dark()
        }
    }
    /// `mode` = "light" | "dark" | "system" (anything else = system); system Light/VibrantLight -> light, else dark.
    pub fn resolve(mode: &str, system: WindowAppearance) -> Self {
        match mode {
            "light" => Self::light(),
            "dark" => Self::dark(),
            _ => match system {
                WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
                _ => Self::dark(),
            },
        }
    }
}

/// The active theme (set as a global by the shell).
pub fn theme(cx: &App) -> Theme {
    *cx.global::<Theme>()
}
