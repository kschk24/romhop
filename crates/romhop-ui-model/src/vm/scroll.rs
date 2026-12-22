//! Scrollbar thumb geometry (spec §4.6). All lengths in px.

/// Shortest thumb that can still be grabbed.
pub const MIN_THUMB: f32 = 24.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thumb {
    /// Distance from the top of the track.
    pub top: f32,
    pub len: f32,
}

/// `viewport` = visible height, `max` = how far the content can scroll, `scrolled` = how far it has,
/// `track` = height the thumb can move in. `None` when nothing overflows.
pub fn thumb(viewport: f32, max: f32, scrolled: f32, track: f32) -> Option<Thumb> {
    if max <= 0.5 || viewport <= 0. || track <= 0. {
        return None;
    }
    let len = (track * viewport / (viewport + max)).max(MIN_THUMB).min(track);
    let top = (scrolled / max).clamp(0., 1.) * (track - len);
    Some(Thumb { top, len })
}

/// Scroll position that puts the thumb's top at `top` (the reverse of [`thumb`], for dragging).
pub fn scrolled_for(top: f32, len: f32, max: f32, track: f32) -> f32 {
    if track <= len {
        return 0.;
    }
    (top / (track - len)).clamp(0., 1.) * max
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_thumb_without_overflow() {
        assert_eq!(thumb(400., 0., 0., 400.), None);
        assert_eq!(thumb(0., 100., 0., 400.), None);
    }

    #[test]
    fn thumb_length_and_position_follow_the_content() {
        let top = thumb(400., 400., 0., 400.).unwrap();
        assert_eq!(top, Thumb { top: 0., len: 200. });
        assert_eq!(thumb(400., 400., 400., 400.).unwrap().top, 200.);
        assert_eq!(thumb(400., 400., 900., 400.).unwrap().top, 200.);
        assert_eq!(thumb(400., 100_000., 0., 400.).unwrap().len, MIN_THUMB);
    }

    #[test]
    fn dragging_maps_back_to_the_scroll_position() {
        let t = thumb(400., 1200., 300., 392.).unwrap();
        assert!((scrolled_for(t.top, t.len, 1200., 392.) - 300.).abs() < 0.01);
        assert_eq!(scrolled_for(-5., t.len, 1200., 392.), 0.);
        assert_eq!(scrolled_for(9999., t.len, 1200., 392.), 1200.);
    }
}
