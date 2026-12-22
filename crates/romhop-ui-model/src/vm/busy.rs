//! Gallery busy-state selection (TASK-072.20). Pure logic; the animation is `romhop_gui::widgets::busy`.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BusyState {
    /// RomM URL or token missing: empty state with Run wizard / Open Settings.
    NotConfigured,
    Loading,
    Scanning,
    Error(String),
    Loaded,
}

/// Priority: error shown only when nothing is busy; `Scanning` beats `Loading`; `NotConfigured` beats all
/// except an active scan/load after the wizard finished (a connection exists, never show the empty state then).
pub fn select(configured: bool, loading: bool, scanning: bool, error: Option<&str>) -> BusyState {
    if scanning {
        BusyState::Scanning
    } else if loading {
        BusyState::Loading
    } else if !configured {
        BusyState::NotConfigured
    } else if let Some(e) = error {
        BusyState::Error(e.to_string())
    } else {
        BusyState::Loaded
    }
}

/// Text next to the animated dots: "Scan running…", "Loading library…"; `None` for the other states.
pub fn label(state: &BusyState) -> Option<&'static str> {
    match state {
        BusyState::Scanning => Some("Scan running…"),
        BusyState::Loading => Some("Loading library…"),
        _ => None,
    }
}
