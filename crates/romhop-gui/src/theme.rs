//! Theme tokens (spec §7): three families (moss = default, charcoal, espresso), each dark + light.
//! Auto-follows the system scheme unless `Settings.theme_mode` forces "light"/"dark".
//! Colors come from docs/design/ui-template-v2*.svg; tests/theme.rs locks their contrast.
use gpui::{App, Global, Rgba, WindowAppearance, rgb};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// Window background.
    pub bg: Rgba,
    /// Cards, bars, side panel.
    pub panel: Rgba,
    /// Surfaces above a panel (dialogs).
    pub raised: Rgba,
    /// Emphasis: yellow in dark themes, olive in light ones (yellow is unreadable on light panels).
    pub accent: Rgba,
    /// Text on an `accent` fill.
    pub on_accent: Rgba,
    pub text: Rgba,
    pub text_dim: Rgba,
    pub border: Rgba,
    pub ok: Rgba,
    pub warn: Rgba,
    pub error: Rgba,
    /// Highlight palette (docs/design/autumn-carnival.gpl), the same in every theme.
    pub olive: Rgba,
    pub yellow: Rgba,
    pub orange: Rgba,
    /// Text on an `olive` fill.
    pub on_olive: Rgba,
    /// Text on a `yellow` or `orange` fill.
    pub ink: Rgba,
    pub radius: f32,
    pub font_size: f32,
}

impl Global for Theme {}

impl Theme {
    /// Theme families accepted by [`Theme::resolve`]; the first one is the default.
    pub const FAMILIES: [&'static str; 3] = ["moss", "charcoal", "espresso"];

    pub fn moss_dark() -> Self {
        Self::dark_base()
    }

    pub fn moss_light() -> Self {
        Self {
            bg: rgb(0xdbdfcb),
            panel: rgb(0xeef1e0),
            raised: rgb(0xfafbf4),
            border: rgb(0xbdc0ab),
            text: rgb(0x1a1c12),
            text_dim: rgb(0x575a4d),
            on_olive: rgb(0xeef1e0),
            on_accent: rgb(0xeef1e0),
            ink: rgb(0x10110b),
            ..Self::light_base()
        }
    }

    pub fn charcoal_dark() -> Self {
        Self {
            bg: rgb(0x11100f),
            panel: rgb(0x1d1c19),
            raised: rgb(0x2d2b28),
            border: rgb(0x3a3936),
            on_accent: rgb(0x11100f),
            ink: rgb(0x11100f),
            ..Self::dark_base()
        }
    }

    pub fn charcoal_light() -> Self {
        Self {
            bg: rgb(0xdedcd8),
            panel: rgb(0xf0eeeb),
            raised: rgb(0xfbfaf9),
            border: rgb(0xc0bdb9),
            text: rgb(0x1e1a11),
            text_dim: rgb(0x5d574c),
            on_olive: rgb(0xf0eeeb),
            on_accent: rgb(0xf0eeeb),
            ink: rgb(0x13100a),
            ..Self::light_base()
        }
    }

    pub fn espresso_dark() -> Self {
        Self {
            bg: rgb(0x150f0b),
            panel: rgb(0x211a15),
            raised: rgb(0x322922),
            border: rgb(0x413730),
            on_accent: rgb(0x150f0b),
            ink: rgb(0x150f0b),
            ..Self::dark_base()
        }
    }

    pub fn espresso_light() -> Self {
        Self {
            bg: rgb(0xe7dacb),
            panel: rgb(0xf8ece0),
            raised: rgb(0xfef9f4),
            border: rgb(0xcabbab),
            text: rgb(0x201911),
            text_dim: rgb(0x5f564c),
            on_olive: rgb(0xf8ece0),
            on_accent: rgb(0xf8ece0),
            ink: rgb(0x14100a),
            ..Self::light_base()
        }
    }

    /// What all dark themes share. Neutrals are moss; the other families override them.
    fn dark_base() -> Self {
        Self {
            dark: true,
            bg: rgb(0x101109),
            panel: rgb(0x1b1d13),
            raised: rgb(0x2a2d20),
            accent: rgb(0xf7d145),
            on_accent: rgb(0x101109),
            text: rgb(0xede8d8),
            text_dim: rgb(0xa69e8d),
            border: rgb(0x383b2e),
            ok: rgb(0x40a961),
            warn: rgb(0xfaa61a),
            error: rgb(0xef6662),
            olive: rgb(0x435c00),
            yellow: rgb(0xf7d145),
            orange: rgb(0xf58732),
            on_olive: rgb(0xede8d8),
            ink: rgb(0x101109),
            radius: 6.,
            font_size: 13.,
        }
    }

    /// What all light themes share; every light theme sets its own neutrals.
    fn light_base() -> Self {
        Self {
            dark: false,
            accent: rgb(0x435c00),
            ok: rgb(0x1f6c39),
            warn: rgb(0x83550d),
            error: rgb(0xb32229),
            ..Self::dark_base()
        }
    }

    /// `family` = one of [`Theme::FAMILIES`] (anything else = moss). `mode` = "light" | "dark" | "system"
    /// (anything else = system); system Light/VibrantLight -> light, else dark.
    pub fn resolve(family: &str, mode: &str, system: WindowAppearance) -> Self {
        let dark = match mode {
            "light" => false,
            "dark" => true,
            _ => !matches!(system, WindowAppearance::Light | WindowAppearance::VibrantLight),
        };
        match (family, dark) {
            ("charcoal", true) => Self::charcoal_dark(),
            ("charcoal", false) => Self::charcoal_light(),
            ("espresso", true) => Self::espresso_dark(),
            ("espresso", false) => Self::espresso_light(),
            (_, true) => Self::moss_dark(),
            (_, false) => Self::moss_light(),
        }
    }
}

/// The active theme (set as a global by the shell).
pub fn theme(cx: &App) -> Theme {
    *cx.global::<Theme>()
}
