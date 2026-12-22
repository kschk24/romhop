//! Theme resolution and WCAG contrast of every text/background pair the GUI renders.
use gpui::{Rgba, WindowAppearance::*};
use romhop_gui::theme::Theme;

fn luminance(c: Rgba) -> f32 {
    let lin = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

fn contrast(a: Rgba, b: Rgba) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn all_themes() -> impl Iterator<Item = (String, Theme)> {
    Theme::FAMILIES
        .into_iter()
        .flat_map(|f| ["dark", "light"].map(|m| (format!("{f} {m}"), Theme::resolve(f, m, Dark))))
}

fn check(pairs: &[(&str, Rgba, Rgba)], theme: &str, need: f32) {
    for (name, fg, bg) in pairs {
        let c = contrast(*fg, *bg);
        assert!(c >= need, "{theme}: {name} is {c:.2}, needs {need}");
    }
}

#[test]
fn every_text_pair_meets_aa() {
    for (name, t) in all_themes() {
        let pairs = [
            ("text on bg", t.text, t.bg),
            ("text on panel", t.text, t.panel),
            ("text on raised", t.text, t.raised),
            ("text on control", t.text, t.control),
            ("text on control_hover", t.text, t.control_hover),
            ("text_dim on bg", t.text_dim, t.bg),
            ("text_dim on panel", t.text_dim, t.panel),
            ("text_dim on raised", t.text_dim, t.raised),
            ("accent on bg", t.accent, t.bg),
            ("accent on panel", t.accent, t.panel),
            ("accent on raised", t.accent, t.raised),
            ("ok on panel", t.ok, t.panel),
            ("ok on raised", t.ok, t.raised),
            ("ok on bg", t.ok, t.bg),
            ("warn on bg", t.warn, t.bg),
            ("warn on panel", t.warn, t.panel),
            ("warn on raised", t.warn, t.raised),
            ("error on bg", t.error, t.bg),
            ("error on panel", t.error, t.panel),
            ("error on raised", t.error, t.raised),
            ("bg on ok", t.bg, t.ok),
            ("on_accent on accent", t.on_accent, t.accent),
            ("on_accent on accent_hover", t.on_accent, t.accent_hover),
            ("on_error on error", t.on_error, t.error),
            ("on_error on error_hover", t.on_error, t.error_hover),
            ("on_olive on olive", t.on_olive, t.olive),
            ("ink on yellow", t.ink, t.yellow),
            ("ink on orange", t.ink, t.orange),
        ];
        check(&pairs, &name, 4.5);
    }
}

#[test]
fn every_edge_and_glyph_pair_meets_3_to_1() {
    for (name, t) in all_themes() {
        let pairs = [
            ("border_strong on bg", t.border_strong, t.bg),
            ("border_strong on raised", t.border_strong, t.raised),
            ("border_strong on panel", t.border_strong, t.panel),
            ("error on panel", t.error, t.panel),
            ("error glyph on control", t.error, t.control),
            ("text_dim on panel", t.text_dim, t.panel),
            ("focus on raised", t.focus, t.raised),
            ("focus on panel", t.focus, t.panel),
        ];
        check(&pairs, &name, 3.0);
    }
}

#[test]
fn resolve_picks_family_and_mode() {
    let all: Vec<Theme> = Theme::FAMILIES
        .iter()
        .flat_map(|f| ["dark", "light"].map(|m| Theme::resolve(f, m, Dark)))
        .collect();
    for (i, a) in all.iter().enumerate() {
        assert_eq!(a.dark, i % 2 == 0);
        assert!(all[i + 1..].iter().all(|b| a != b), "theme {i} is a duplicate");
        assert_eq!(
            (a.olive, a.yellow, a.orange),
            (all[0].olive, all[0].yellow, all[0].orange)
        );
    }
    // Forced mode beats the system; "system" follows it.
    assert_eq!(Theme::resolve("espresso", "dark", Light), Theme::espresso_dark());
    assert_eq!(
        Theme::resolve("espresso", "system", VibrantLight),
        Theme::espresso_light()
    );
    assert_eq!(
        Theme::resolve("espresso", "system", VibrantDark),
        Theme::espresso_dark()
    );
    // The stored default ("default") and unknown names fall back to moss.
    assert_eq!(Theme::resolve("default", "dark", Light), Theme::moss_dark());
    assert_eq!(Theme::resolve("neon", "light", Dark), Theme::moss_light());
}
