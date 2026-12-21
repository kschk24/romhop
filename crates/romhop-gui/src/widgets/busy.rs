//! Animated busy indicator: three moving dots plus a label (TASK-072.20). Animation lives here only.
use gpui::{AnyElement, App, ElementId};

/// `label` ("Scan running…") followed by three dots that animate (opacity wave, ~1 s loop). `id` keeps the
/// animation state; theme colors via `theme(cx)`. Used by the gallery for the Loading / Scanning states.
pub fn busy_indicator(_id: impl Into<ElementId>, _label: &str, _cx: &App) -> AnyElement {
    todo!("busy-view")
}
