//! Desktop notification sender (unit notify, TASK-072.11). Linux: `notify-send` subprocess (no extra
//! crate); missing binary = `Err`, never a panic. Rules live in `model::vm::notify::notification_for`.
use romhop_ui_model::vm::notify::Notification;

/// Send one notification (app name "romhop").
pub fn send(n: &Notification) -> std::io::Result<()> {
    let urgency = if n.critical { "critical" } else { "normal" };
    let status = std::process::Command::new("notify-send")
        .args(["-a", "romhop", "-u", urgency, "-t", "4000", &n.title, &n.body])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("notify-send exited with {status}")))
    }
}
