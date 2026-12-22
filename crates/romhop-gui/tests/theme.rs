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

#[test]
fn every_text_pair_meets_aa() {
    for family in Theme::FAMILIES {
        for mode in ["dark", "light"] {
            let t = Theme::resolve(family, mode, Dark);
            let mut pairs = vec![
                ("on_accent/accent", t.on_accent, t.accent),
                ("on_olive/olive", t.on_olive, t.olive),
                ("ink/yellow", t.ink, t.yellow),
                ("ink/orange", t.ink, t.orange),
                // Gallery "Downloaded" badge and checkbox tick.
                ("bg/ok", t.bg, t.ok),
                ("bg/accent", t.bg, t.accent),
            ];
            for bg in [t.bg, t.panel, t.raised] {
                pairs.extend([
                    ("text", t.text, bg),
                    ("text_dim", t.text_dim, bg),
                    ("accent", t.accent, bg),
                    ("ok", t.ok, bg),
                    ("warn", t.warn, bg),
                    ("error", t.error, bg),
                ]);
            }
            for (name, fg, bg) in pairs {
                let c = contrast(fg, bg);
                assert!(c >= 4.5, "{family} {mode}: {name} on {bg:?} is {c:.2}");
            }
        }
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
