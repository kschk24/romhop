//! Window layout numbers of the stripe frame (spec §5.1), in one place. All values in px.
//! `w` is the window width.

pub const MIN_W: f32 = 820.;
pub const MIN_H: f32 = 600.;

/// Content panel: this far from the left and right window edge.
pub const SIDE: f32 = 68.;
pub const CONTENT_TOP: f32 = 104.;
/// Distance of the content panel from the bottom edge.
pub const CONTENT_BOTTOM: f32 = 60.;
/// Width of the detail and Tools panels, and their gap to the main panel.
pub const PANEL_W: f32 = 284.;
pub const PANEL_GAP: f32 = 12.;

/// Tabs: size, left edge of the first one, distance between left edges, top edge, and the bottom
/// edge of the active one (which disappears behind the content panel).
pub const TAB_W: f32 = 70.;
pub const TAB_H: f32 = 30.;
pub const TAB_X: f32 = 71.;
pub const TAB_STEP: f32 = 86.;
pub const TAB_TOP: f32 = 63.;
pub const TAB_ACTIVE_BOTTOM: f32 = 110.;

/// Left edge of the update banner slot in the header.
pub const BANNER_X: f32 = 336.;

pub fn content_width(w: f32) -> f32 {
    (w - 2. * SIDE).max(0.)
}

/// Width of the main panel while a side panel of `PANEL_W` is (not) shown next to it.
pub fn main_width(w: f32, side_panel: bool) -> f32 {
    let side = if side_panel { PANEL_W + PANEL_GAP } else { 0. };
    (content_width(w) - side).max(0.)
}

/// The three bottom stripe arms shorten below 1280 px, so the footer keeps room: factor 1 at 1280,
/// 0.45 at 820.
pub fn arm_scale(w: f32) -> f32 {
    (0.45 + 0.55 * (w - MIN_W) / 460.).clamp(0.45, 1.)
}

/// Right edge of the footer content, left of the bottom arms.
pub fn footer_right(w: f32) -> f32 {
    w - 56. - 239. * arm_scale(w) - 18.67
}

/// Toast stack: distance from the window top. In the Library it sits below the filter rows.
pub fn toast_top(library: bool) -> f32 {
    CONTENT_TOP + if library { 92. } else { 12. }
}

/// Toast stack: distance from the right window edge, 12 px inside the main panel.
pub fn toast_right(side_panel: bool) -> f32 {
    SIDE + 12. + if side_panel { PANEL_W + PANEL_GAP } else { 0. }
}

/// Footer: under 720 px of content the lamp shows only its glyph and texts shorten (spec §8).
pub fn footer_compact(w: f32) -> bool {
    footer_right(w) - SIDE < 720.
}

/// Settings: the Tools panel stands beside the form from this window width on (spec §9.1).
pub fn tools_beside(w: f32) -> bool {
    w >= 1080.
}

/// Settings: width of the label column for a form of `inner` px (spec §9.1).
pub fn settings_label_w(inner: f32) -> f32 {
    if inner <= 760. { 290. } else { 400. }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_at_the_four_reference_widths() {
        let at = |w| (content_width(w), main_width(w, true), footer_right(w).round());
        assert_eq!(at(820.), (684., 388., 638.));
        assert_eq!(at(1080.), (944., 648., 823.));
        assert_eq!(at(1280.), (1144., 848., 966.));
        assert_eq!(at(1920.), (1784., 1488., 1606.));
    }

    #[test]
    fn arms_keep_their_bounds() {
        assert_eq!(arm_scale(MIN_W), 0.45);
        assert_eq!(arm_scale(1280.), 1.);
        assert_eq!(arm_scale(400.), 0.45);
        assert_eq!(arm_scale(4000.), 1.);
    }
}
