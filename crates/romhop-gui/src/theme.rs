//! Theme tokens (spec §7): three families (moss = default, charcoal, espresso), each dark + light.
//! Auto-follows the system scheme unless `Settings.theme_mode` forces "light"/"dark".
//! Colors come from docs/design/ui-template-v2*.svg; tests/theme.rs locks their contrast.
use std::borrow::Cow;

use gpui::{App, FontFeatures, Global, Rgba, Styled, WindowAppearance, px, rgb, rgba};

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
    /// Secondary button, dropdown trigger, progress track. Text on it MUST be `text`, not `text_dim`.
    pub control: Rgba,
    pub control_hover: Rgba,
    /// Edges of inputs, checkboxes, menus and dialogs (3:1).
    pub border_strong: Rgba,
    /// Hover fill of a primary button.
    pub accent_hover: Rgba,
    /// Text on an `error` fill.
    pub on_error: Rgba,
    /// Hover fill of a danger button.
    pub error_hover: Rgba,
    /// Keyboard focus ring.
    pub focus: Rgba,
    /// Dims the window behind a dialog; the same in every theme.
    pub scrim: Rgba,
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
    /// Panels, bars, tiles, dialogs, menus, toasts.
    pub radius: f32,
    /// Buttons, inputs, checkboxes, badges, tooltips.
    pub radius_sm: f32,
    /// Body text, buttons, inputs.
    pub font_size: f32,
    /// Secondary text, tile names, badges, tabs, footer status.
    pub font_size_sm: f32,
    /// Panel, section and dialog titles (bold).
    pub font_size_title: f32,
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
            control: rgb(0xdbdfcb),
            control_hover: rgb(0xc8ccb8),
            border_strong: rgb(0x797b6b),
            on_error: rgb(0xeef1e0),
            focus: rgb(0x1a1c12),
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
            control: rgb(0x3a3936),
            control_hover: rgb(0x4c4a46),
            border_strong: rgb(0x79766f),
            on_error: rgb(0x11100f),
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
            control: rgb(0xdedcd8),
            control_hover: rgb(0xcbc9c4),
            border_strong: rgb(0x7e7a74),
            on_error: rgb(0xf0eeeb),
            focus: rgb(0x1e1a11),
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
            control: rgb(0x413730),
            control_hover: rgb(0x524941),
            border_strong: rgb(0x7d756b),
            on_error: rgb(0x150f0b),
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
            control: rgb(0xe7dacb),
            control_hover: rgb(0xd3c7b8),
            border_strong: rgb(0x83776a),
            on_error: rgb(0xf8ece0),
            focus: rgb(0x201911),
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
            control: rgb(0x383b2e),
            control_hover: rgb(0x4a4c3f),
            border_strong: rgb(0x77786a),
            accent_hover: rgb(0xf9df7d),
            on_error: rgb(0x101109),
            error_hover: rgb(0xf28581),
            focus: rgb(0xede8d8),
            scrim: rgba(0x00000099),
            warn: rgb(0xfaa61a),
            error: rgb(0xef6662),
            olive: rgb(0x435c00),
            yellow: rgb(0xf7d145),
            orange: rgb(0xf58732),
            on_olive: rgb(0xede8d8),
            ink: rgb(0x101109),
            radius: 8.,
            radius_sm: 4.,
            font_size: 13.,
            font_size_sm: 12.,
            font_size_title: 16.,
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
            accent_hover: rgb(0x5a701f),
            error_hover: rgb(0xb9343a),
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

/// Bundled UI font (SIL OFL 1.1, `assets/fonts/OFL.txt`), so the app looks the same everywhere.
pub const FONT_FAMILY: &str = "JetBrains Mono";

/// Bundled font for long prose: game descriptions and release notes (SIL OFL 1.1,
/// `assets/fonts/IBMPlexSans-OFL.txt`).
pub const PROSE_FONT_FAMILY: &str = "IBM Plex Sans";

/// Set once the bundled font is registered.
struct FontLoaded;
impl Global for FontLoaded {}

/// Register the bundled fonts. Call before the first window opens. On failure the app keeps the
/// system font.
pub fn load_fonts(cx: &mut App) {
    let fonts = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-Bold.ttf").as_slice()),
    ];
    match cx.text_system().add_fonts(fonts) {
        Ok(()) => cx.set_global(FontLoaded),
        Err(e) => eprintln!("romhop: bundled font not loaded ({e}); using the system font"),
    }
}

/// The base text style of a window or of a view drawn outside it (tooltips): size, color, font.
/// Ligatures are off so `//` in a URL stays two slashes.
pub fn text_root<E: Styled>(el: E, cx: &App) -> E {
    let t = theme(cx);
    let el = el
        .text_color(t.text)
        .text_size(px(t.font_size))
        .font_features(FontFeatures::disable_ligatures());
    if cx.has_global::<FontLoaded>() {
        el.font_family(FONT_FAMILY)
    } else {
        el
    }
}

/// The prose font on `el`; the system font stays if the bundled fonts did not load.
pub fn prose<E: Styled>(el: E, cx: &App) -> E {
    if cx.has_global::<FontLoaded>() {
        el.font_family(PROSE_FONT_FAMILY)
    } else {
        el
    }
}
