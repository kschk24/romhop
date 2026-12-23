//! Desktop notification rules.
//! Sending is `romhop_gui::notify` through the `Platform` trait.
use crate::events::ActivityEvent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub title: String,
    pub body: String,
    /// Errors: critical urgency; everything else informational.
    pub critical: bool,
}

/// Notification for `event`, or `None`: only when `enabled` (`Settings.desktop_notifications`)
/// and the window is not focused. Which kinds notify MUST match Python.
pub fn notification_for(event: &ActivityEvent, enabled: bool, window_focused: bool) -> Option<Notification> {
    if !enabled || window_focused {
        return None;
    }
    let critical = event.is_error();
    Some(Notification {
        title: if critical {
            "romhop — Error".to_string()
        } else {
            "romhop".to_string()
        },
        body: event.message.clone(),
        critical,
    })
}

/// "Still running" hint when the window is closed to the tray: shown once per session.
/// Informational, not an `ActivityEvent`, so the activity log stays clean.
#[derive(Debug, Default)]
pub struct CloseHint {
    shown: bool,
}

impl CloseHint {
    pub fn new() -> Self {
        Self::default()
    }
    /// The hint for the first close, `None` afterwards.
    pub fn on_close(&mut self, sync_enabled: bool) -> Option<Notification> {
        if std::mem::replace(&mut self.shown, true) {
            return None;
        }
        Some(Notification {
            title: "romhop".to_string(),
            body: if sync_enabled {
                "Still running — save-sync active."
            } else {
                "Still running in the tray."
            }
            .to_string(),
            critical: false,
        })
    }
}
