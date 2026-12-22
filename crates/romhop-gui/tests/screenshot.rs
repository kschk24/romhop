//! Renders the app with fake data into PNGs without opening a window, to compare against
//! docs/design/screens. Ignored by default (needs a GPU):
//! `ROMHOP_SHOTS=/tmp/shots cargo test -p romhop-gui --test screenshot -- --ignored`
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui::{
    App, AppContext as _, HeadlessAppContext, KeyDownEvent, KeyUpEvent, Keystroke, PlatformInput, Window, px, size,
};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::shell::Shell;
use romhop_gui::theme::{Theme, load_fonts};
use romhop_ui_model::events::{ActivityEvent, UpdateEvent};
use romhop_ui_model::fakes::{FakeLibrary, Fakes, downloads_state, queued_game, sample_roms};
use romhop_ui_model::services::DownloadService;
use romhop_ui_model::services::{SettingsService as _, UpdateInfo};
use romhop_ui_model::vm::conflict::{ConflictRequest, PullConflict};
use romhop_ui_model::{ActivityKind, AppEvent, Current, DialogRequest, DownloadsState, Phase, QueueEntry, Route};

#[path = "../examples/widgets/page.rs"]
mod widgets_page;
use widgets_page::WidgetsPage;

struct Shot {
    name: &'static str,
    width: f32,
    height: f32,
    theme: Theme,
    route: Route,
    dialog: Option<DialogRequest>,
}

/// Game 2 of the sample downloads with three behind it, or a run that ended with a failure.
fn footer_state(running: bool) -> DownloadsState {
    let mut state = downloads_state();
    if running {
        let mut rom = sample_roms().remove(1);
        rom.name = "Frog Quest".into();
        state.current = Some(Current {
            game: Arc::new(queued_game(rom)),
            done: 12 << 20,
            total: Some(40 << 20),
            phase: Phase::Downloading,
        });
        state.waiting = sample_roms()
            .into_iter()
            .skip(3)
            .map(|r| QueueEntry::Game(queued_game(r)))
            .collect();
        state.remaining.games = 4;
        state.speed.now = 1_258_291;
    } else {
        state.run.downloaded = 4;
        state.run.failed = 1;
    }
    state
}

fn show_footer(
    fake: &Fakes,
    shell: &mut Shell,
    running: bool,
    window: &mut gpui::Window,
    cx: &mut gpui::Context<Shell>,
) {
    let selected = sample_roms().into_iter().take(3).collect();
    let mut show = |state: DownloadsState, shell: &mut Shell, cx: &mut gpui::Context<Shell>| {
        fake.downloads.set_state(state);
        let event = AppEvent::Downloads(DownloadService::state(&*fake.downloads));
        shell.handle(event, Some(window), cx);
    };
    show(footer_state(true), shell, cx);
    shell.handle(AppEvent::SelectionChanged(selected), None, cx);
    show(footer_state(running), shell, cx);
}

/// An update blocked by a download, one error toast and one info toast.
fn notice_events() -> Vec<AppEvent> {
    let toast = |kind, message: &str| {
        AppEvent::Activity(ActivityEvent {
            kind,
            message: message.into(),
            timestamp: SystemTime::now(),
        })
    };
    vec![
        AppEvent::Update(UpdateEvent::Available(UpdateInfo {
            version: "1.3.0".into(),
            prerelease: false,
            notes_url: String::new(),
        })),
        AppEvent::Downloads(Arc::new(footer_state(true))),
        toast(
            ActivityKind::Error,
            "Pull failed: could not reach romm.local. Check the connection in Settings.",
        ),
        toast(ActivityKind::UploadDone, "Uploaded Frog Quest"),
    ]
}

fn press(key: &'static str, window: &mut Window, cx: &mut App) {
    let keystroke = Keystroke::parse(key).unwrap();
    let down = KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    };
    window.dispatch_event(PlatformInput::KeyDown(down), cx);
    window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
}

fn busy(shot: &str) -> bool {
    shot == "wizard-testing" || shot == "wizard-saving"
}

/// "library-many" has more games than fit, so tiles wrap and the scrollbar shows.
fn fakes(shot: &str) -> Fakes {
    let mut fakes = Fakes::new();
    if shot.starts_with("detail") {
        let text = "A tree frog crosses a flooded valley to bring the lanterns back before the first frost. ";
        *fakes.library.summary.lock().unwrap() = Some(text.repeat(6));
        if shot == "detail-min" || shot == "detail-light" {
            fakes.library.downloaded.lock().unwrap().insert(sample_roms()[0].id);
        }
    }
    if shot == "wizard-failed" {
        *fakes.settings.ping_ok.lock().unwrap() = false;
    }
    if shot == "wizard-missing" {
        Arc::get_mut(&mut fakes.settings).unwrap().retroarch = None;
    }
    if shot == "wizard-missing" || shot == "wizard-problem" {
        let mut settings = fakes.settings.load();
        settings.roms_root = if shot == "wizard-problem" {
            "/proc/roms".into()
        } else {
            PathBuf::new()
        };
        fakes.settings.save(&settings).unwrap();
    }
    if shot == "library-many" {
        let roms = sample_roms().into_iter().cycle().take(40).zip(1..).map(|(mut r, id)| {
            r.id = id;
            r.name = format!("A rather long game name {id}");
            r
        });
        fakes.library = Arc::new(FakeLibrary::with_roms(roms.collect()));
    }
    fakes
}

#[test]
#[ignore = "writes screenshots; needs a GPU"]
fn screenshots() {
    let dir = PathBuf::from(std::env::var("ROMHOP_SHOTS").expect("set ROMHOP_SHOTS to an output folder"));
    std::fs::create_dir_all(&dir).unwrap();
    let shot = |name, width, height, theme, route| Shot {
        name,
        width,
        height,
        theme,
        route,
        dialog: None,
    };
    let shots = [
        shot("library", 1280., 800., Theme::moss_dark(), Route::Library),
        shot("library-light", 1280., 800., Theme::moss_light(), Route::Library),
        shot("library-min", 820., 600., Theme::moss_dark(), Route::Library),
        shot("settings", 1280., 800., Theme::moss_dark(), Route::Settings),
        shot("settings-light", 1280., 800., Theme::moss_light(), Route::Settings),
        shot("settings-min", 820., 600., Theme::moss_dark(), Route::Settings),
        shot("settings-invalid", 1280., 800., Theme::moss_dark(), Route::Settings),
        shot("settings-end", 1280., 800., Theme::moss_dark(), Route::Settings),
        shot("settings-end-min", 820., 600., Theme::moss_dark(), Route::Settings),
        shot("settings-nohit", 1280., 800., Theme::moss_dark(), Route::Settings),
        shot("activity-empty", 1280., 800., Theme::moss_dark(), Route::ActivityLog),
        shot("activity-min", 820., 600., Theme::moss_dark(), Route::ActivityLog),
        shot("activity", 1280., 800., Theme::moss_dark(), Route::ActivityLog),
        shot("footer-running", 1280., 800., Theme::moss_dark(), Route::Library),
        shot("footer-running-min", 820., 600., Theme::moss_dark(), Route::Library),
        shot("footer-failed", 1280., 800., Theme::moss_dark(), Route::Library),
        shot("footer-failed-min", 820., 600., Theme::moss_dark(), Route::Library),
        shot("library-many", 1280., 800., Theme::moss_dark(), Route::Library),
        shot("detail", 1280., 800., Theme::moss_dark(), Route::Library),
        shot("detail-min", 820., 600., Theme::moss_dark(), Route::Library),
        shot("detail-light", 1280., 800., Theme::moss_light(), Route::Library),
        shot("detail-failed", 1280., 800., Theme::moss_dark(), Route::Library),
        shot("detail-expanded", 1280., 800., Theme::moss_dark(), Route::Library),
        shot("notices", 1280., 800., Theme::moss_dark(), Route::Library),
        shot("notices-min", 820., 600., Theme::moss_dark(), Route::Library),
        Shot {
            dialog: Some(DialogRequest::WhatsNew),
            ..shot("whats-new", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::WhatsNew),
            ..shot("whats-new-min", 820., 600., Theme::moss_light(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Wizard),
            ..shot("wizard", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Wizard),
            ..shot("wizard-folders", 820., 600., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Wizard),
            ..shot("wizard-finish", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Wizard),
            ..shot("wizard-testing", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Wizard),
            ..shot("wizard-failed", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Wizard),
            ..shot("wizard-missing", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Wizard),
            ..shot("wizard-problem", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Wizard),
            ..shot("wizard-saving", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Upload),
            ..shot("dialog", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Upload),
            ..shot("dialog-min", 820., 600., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Conflict(ConflictRequest {
                conflict: PullConflict {
                    file_name: "Lantern Bay.srm".into(),
                    local_modified: SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
                    remote_updated: Some("2027-01-16T09:40:00Z".into()),
                },
                reply: std::sync::mpsc::channel().0,
            })),
            ..shot("conflict", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        Shot {
            dialog: Some(DialogRequest::Remove(sample_roms().into_iter().take(1).collect())),
            ..shot("remove", 1280., 800., Theme::moss_dark(), Route::Library)
        },
        // More games than fit: the body scrolls, title and buttons stay.
        Shot {
            dialog: Some(DialogRequest::Remove(
                sample_roms()
                    .into_iter()
                    .cycle()
                    .take(30)
                    .map(|mut r| {
                        r.missing_from_fs = true;
                        r
                    })
                    .collect(),
            )),
            ..shot("dialog-tall", 820., 600., Theme::moss_dark(), Route::Library)
        },
    ];
    for s in shots {
        let text = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        let (events, rx) = romhop_ui_model::channel();
        let fake = fakes(s.name);
        let ui = Ui {
            services: fake.services(),
            events,
            platform: Arc::new(NullPlatform),
        };
        cx.update(|cx| {
            load_fonts(cx);
            romhop_gui::widgets::focus::bind_keys(cx);
            cx.set_global(s.theme);
            cx.set_global(ui.clone());
        });
        let window = cx
            .open_window(size(px(s.width), px(s.height)), |_, cx| {
                cx.new(|cx| {
                    let mut shell = Shell::new(ui, rx, None, cx);
                    shell.route = s.route;
                    if let Some(d) = s.dialog {
                        shell.open_dialog(d, cx);
                    }
                    shell
                })
            })
            .unwrap();
        // Let loads finish and the shell drain its events.
        for _ in 0..5 {
            cx.advance_clock(Duration::from_millis(100));
            cx.run_until_parked();
        }
        // Toasts expire by the wall clock.
        std::thread::sleep(Duration::from_millis(4100));
        if s.name.starts_with("detail") {
            if s.name == "detail-failed" {
                *fake.library.fail.lock().unwrap() = Some("offline".into());
            }
            cx.update_window(window.into(), |root, window, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                let rom = sample_roms().remove(0);
                shell.update(cx, |shell, cx| {
                    shell.handle(AppEvent::RomFocused(rom), Some(window), cx)
                });
            })
            .unwrap();
            for _ in 0..3 {
                cx.advance_clock(Duration::from_millis(100));
                cx.run_until_parked();
            }
            if s.name == "detail-expanded" {
                cx.update_window(window.into(), |root, _, cx| {
                    let shell = root.downcast::<Shell>().unwrap();
                    let detail = shell.read(cx).detail.clone();
                    detail.update(cx, |d, cx| d.toggle_summary(cx));
                })
                .unwrap();
            }
        }
        // Startup already logged the connection.
        if s.name == "activity-empty" {
            cx.update_window(window.into(), |root, _, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                let log = shell.read(cx).activity_log.clone();
                log.update(cx, |log, cx| {
                    log.vm = Default::default();
                    cx.notify();
                });
            })
            .unwrap();
        }
        if s.name == "activity" || s.name == "activity-min" {
            cx.update_window(window.into(), |root, window, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                shell.update(cx, |shell, cx| {
                    for i in 0..30 {
                        let (kind, message) = if i % 4 == 1 {
                            let text = "Sync failed for Night Courier.state1: RomM has no game for this save. \
                                        Run a scan in Settings, then play again.";
                            (ActivityKind::Error, text)
                        } else {
                            (ActivityKind::UploadDone, "Uploaded Copper Gears")
                        };
                        let ev = ActivityEvent {
                            kind,
                            message: message.into(),
                            timestamp: SystemTime::now(),
                        };
                        shell.handle(AppEvent::Activity(ev), Some(window), cx);
                    }
                });
            })
            .unwrap();
        }
        if s.name == "settings-invalid" {
            cx.update_window(window.into(), |root, _, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                let view = shell.read(cx).settings.clone();
                let input = view.read(cx).input("sync_delay_seconds").unwrap().clone();
                input.update(cx, |i, cx| i.edit(cx, |b| b.insert("s")));
            })
            .unwrap();
            // The edit reaches the form only once the update above has ended.
            cx.update_window(window.into(), |root, window, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                let view = shell.read(cx).settings.clone();
                view.update(cx, |v, cx| v.save(window, cx));
            })
            .unwrap();
        }
        if s.name == "settings-nohit" {
            cx.update_window(window.into(), |root, window, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                let view = shell.read(cx).settings.clone();
                view.update(cx, |v, cx| v.test_search("wallpaper", window, cx));
            })
            .unwrap();
        }
        if s.name.starts_with("footer-") {
            let running = s.name.contains("running");
            cx.update_window(window.into(), |root, window, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                shell.update(cx, |shell, cx| {
                    show_footer(&fake, shell, running, window, cx);
                });
            })
            .unwrap();
        }
        if s.name.starts_with("settings-end") {
            cx.update_window(window.into(), |root, _, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                let view = shell.read(cx).settings.clone();
                view.read(cx).scroll().set_offset(gpui::point(px(0.), px(-4000.)));
            })
            .unwrap();
        }
        // Through the wizard by keyboard: five stops to "Next", nine more on the folders page.
        if s.name.starts_with("wizard-") {
            let pages: &[usize] = match s.name {
                "wizard-folders" | "wizard-testing" | "wizard-failed" => &[5],
                // "Detect from RetroArch", six stops after the first field.
                "wizard-missing" => &[5, 6],
                "wizard-finish" => &[5, 9],
                // One more "Enter" on "Finish".
                _ => &[5, 9, 0],
            };
            for (page, &tabs) in pages.iter().enumerate() {
                for key in std::iter::repeat_n("tab", tabs).chain(["enter"]) {
                    cx.update_window(window.into(), |_, window, cx| press(key, window, cx))
                        .unwrap();
                    // These two show the state before the background call returns.
                    let pending = busy(s.name) && key == "enter" && page == pages.len() - 1;
                    if !pending {
                        cx.advance_clock(Duration::from_millis(100));
                        cx.run_until_parked();
                    }
                    cx.update_window(window.into(), |_, window, _| window.refresh())
                        .unwrap();
                }
            }
        }
        // After the sleep, so the info toast is still up.
        if s.name.starts_with("notices") {
            cx.update_window(window.into(), |root, window, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                fake.downloads.set_state(footer_state(true));
                shell.update(cx, |shell, cx| {
                    for e in notice_events() {
                        shell.handle(e, Some(window), cx);
                    }
                });
            })
            .unwrap();
        }
        for _ in 0..3 {
            if !busy(s.name) {
                cx.run_until_parked();
            }
            cx.update_window(window.into(), |_, window, _| window.refresh())
                .unwrap();
        }
        let image = cx.capture_screenshot(window.into()).unwrap();
        image.save(dir.join(format!("{}.png", s.name))).unwrap();
    }
    for (name, theme) in [("widgets", Theme::moss_dark()), ("widgets-light", Theme::moss_light())] {
        let text = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.update(|cx| {
            load_fonts(cx);
            cx.set_global(theme);
        });
        let window = cx
            .open_window(size(px(900.), px(560.)), |_, cx| cx.new(WidgetsPage::new))
            .unwrap();
        cx.run_until_parked();
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update_window(window.into(), |_, window, _| window.refresh())
                .unwrap();
        }
        let image = cx.capture_screenshot(window.into()).unwrap();
        image.save(dir.join(format!("{name}.png"))).unwrap();
    }
}
