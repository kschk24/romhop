//! Windows side of [`Platform`].
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};

use romhop_ui_model::vm::notify::Notification;
use romhop_ui_model::{AppEvent, EventSink};
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager, ToastTemplateType};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Threading::{CreateEventW, GetCurrentThreadId, INFINITE, SetEvent, WaitForSingleObject};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, DispatchMessageW, GetMessageW, MSG, PostThreadMessageW,
    SPI_GETCLIENTAREAANIMATION, SW_SHOWNORMAL, SystemParametersInfoW, TranslateMessage, WM_APP,
};
use windows::core::{BOOL, HSTRING, w};
use windows_registry::CURRENT_USER;

use super::{Platform, PlatformError, PlatformResult, Tray};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The value name the Python app used, so an upgrade leaves one entry.
const RUN_VALUE: &str = "RomHop";
const APP_ID: &str = "romhop";

impl From<windows::core::Error> for PlatformError {
    fn from(e: windows::core::Error) -> Self {
        PlatformError::Other(e.to_string())
    }
}

/// Windows: named event as lock, tray-icon on its own thread, `Run` registry value, `ShellExecute`, toasts.
pub struct SystemPlatform;

impl Platform for SystemPlatform {
    fn single_instance(&self, events: EventSink) -> PlatformResult<bool> {
        single_instance(&HSTRING::from(r"Local\romhop-gui"), events)
    }
    fn tray(&self, events: EventSink) -> PlatformResult<Box<dyn Tray>> {
        super::tray::start(events)
    }
    fn autostart_enabled(&self) -> PlatformResult<bool> {
        Ok(autostart_enabled(RUN_KEY))
    }
    fn set_autostart(&self, enabled: bool) -> PlatformResult<()> {
        set_autostart(RUN_KEY, enabled, &std::env::current_exe()?)
    }
    /// Web addresses only: `ShellExecute` would run a program if given its path.
    fn open_url(&self, url: &str) -> PlatformResult<()> {
        if !url.starts_with("https://") && !url.starts_with("http://") {
            return Err(PlatformError::Other(format!("not a web address: {url}")));
        }
        shell_open(&url.into())
    }
    fn open_folder(&self, path: &Path) -> PlatformResult<()> {
        if !path.is_dir() {
            return Err(PlatformError::Other(format!("no such folder: {}", path.display())));
        }
        shell_open(&path.into())
    }
    fn notify(&self, n: &Notification) -> PlatformResult<()> {
        Ok(notify(n)?)
    }
    /// Settings > Accessibility > Visual effects > Animation effects.
    fn reduced_motion(&self) -> bool {
        let mut animate = BOOL(1);
        // SAFETY: this query writes one BOOL to the pointer.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&raw mut animate).cast()),
                Default::default(),
            )
        };
        read.is_ok() && !animate.as_bool()
    }
}

/// The first instance creates the event. Later ones find it, signal it and exit.
fn single_instance(name: &HSTRING, events: EventSink) -> PlatformResult<bool> {
    // SAFETY: plain calls with valid arguments; nothing runs between them that could reset the last error.
    let (event, exists) = unsafe {
        (
            CreateEventW(None, false, false, name)?,
            GetLastError() == ERROR_ALREADY_EXISTS,
        )
    };
    if exists {
        // SAFETY: `event` is open.
        unsafe {
            // Without it Windows only flashes the taskbar button of the first instance.
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(event)?;
        }
        return Ok(false);
    }
    let event = event.0 as usize;
    std::thread::spawn(move || {
        // SAFETY: never closed, so valid until the process ends.
        while unsafe { WaitForSingleObject(HANDLE(event as _), INFINITE) } == WAIT_OBJECT_0 {
            events.emit(AppEvent::ShowWindow);
        }
    });
    Ok(true)
}

fn autostart_enabled(key: &str) -> bool {
    CURRENT_USER.open(key).and_then(|k| k.get_string(RUN_VALUE)).is_ok()
}

fn set_autostart(key: &str, enabled: bool, exe: &Path) -> PlatformResult<()> {
    if enabled {
        let command = format!("\"{}\" --tray", exe.display());
        CURRENT_USER.create(key)?.set_string(RUN_VALUE, command)?;
    } else if autostart_enabled(key) {
        CURRENT_USER.create(key)?.remove_value(RUN_VALUE)?;
    }
    Ok(())
}

fn shell_open(target: &HSTRING) -> PlatformResult<()> {
    // SAFETY: both strings outlive the call.
    let code = unsafe { ShellExecuteW(None, w!("open"), target, None, None, SW_SHOWNORMAL) };
    // Not a real handle: values up to 32 are error codes.
    match code.0 as usize {
        0..=32 => Err(PlatformError::Other(format!(
            "cannot open {target} (code {})",
            code.0 as usize
        ))),
        _ => Ok(()),
    }
}

fn notify(n: &Notification) -> windows::core::Result<()> {
    // Windows drops toasts of an app it does not know; this is the name it shows.
    CURRENT_USER
        .create(format!(r"Software\Classes\AppUserModelId\{APP_ID}"))?
        .set_string("DisplayName", "romhop")?;
    let xml = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
    let lines = xml.GetElementsByTagName(&"text".into())?;
    for (i, text) in [&n.title, &n.body].into_iter().enumerate() {
        lines.Item(i as u32)?.SetInnerText(&text.as_str().into())?;
    }
    ToastNotificationManager::CreateToastNotifierWithId(&APP_ID.into())?
        .Show(&ToastNotification::CreateToastNotification(&xml)?)
}

/// The tray thread, which a message must wake up.
pub(super) type Waker = u32;

pub(super) fn waker() -> Waker {
    // SAFETY: no arguments, cannot fail.
    unsafe { GetCurrentThreadId() }
}

pub(super) fn wake(thread: Waker) {
    // SAFETY: a thread that is gone makes this fail, nothing else.
    let _ = unsafe { PostThreadMessageW(thread, WM_APP, WPARAM(0), LPARAM(0)) };
}

/// Tray icon and menu get their clicks as window messages, so their thread must pump them.
/// Returns once the sender is gone.
pub(super) fn run_tray<T>(messages: Receiver<T>, mut apply: impl FnMut(T)) {
    let mut msg = MSG::default();
    loop {
        // After every window message: an open menu swallows the wake-up.
        loop {
            match messages.try_recv() {
                Ok(m) => apply(m),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        // SAFETY: `msg` is valid for the calls.
        unsafe {
            if GetMessageW(&mut msg, None, 0, 0).0 <= 0 {
                return;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn autostart_round_trip() {
        let key = format!(r"Software\romhop-test-{}", std::process::id());
        let exe = Path::new(r"C:\my apps\romhop.exe");
        assert!(!autostart_enabled(&key));
        set_autostart(&key, false, exe).unwrap();
        set_autostart(&key, true, exe).unwrap();
        let value = CURRENT_USER.open(&key).unwrap().get_string("RomHop").unwrap();
        assert_eq!(value, r#""C:\my apps\romhop.exe" --tray"#);
        assert!(autostart_enabled(&key));
        set_autostart(&key, false, exe).unwrap();
        assert!(!autostart_enabled(&key));
        CURRENT_USER.remove_tree(&key).unwrap();
    }

    #[test]
    fn second_instance_asks_the_first_to_show() {
        let name = HSTRING::from(format!(r"Local\romhop-test-{}", std::process::id()));
        let (first, shown) = romhop_ui_model::channel();
        let (second, _rx) = romhop_ui_model::channel();
        assert!(single_instance(&name, first).unwrap());
        assert!(!single_instance(&name, second).unwrap());
        for _ in 0..100 {
            if shown.drain().iter().any(|e| matches!(e, AppEvent::ShowWindow)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the first instance was not asked to show its window");
    }

    #[test]
    fn only_web_addresses_and_existing_folders_open() {
        assert!(SystemPlatform.open_url(r"C:\Windows\System32\calc.exe").is_err());
        assert!(
            SystemPlatform
                .open_folder(Path::new(r"C:\Windows\System32\calc.exe"))
                .is_err()
        );
    }
}
