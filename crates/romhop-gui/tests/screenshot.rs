//! Renders the app with fake data into PNGs without opening a window, to compare against
//! docs/design/screens. Ignored by default (needs a GPU):
//! `ROMHOP_SHOTS=/tmp/shots cargo test -p romhop-gui --test screenshot -- --ignored --exact swap_screenshots`
//! writes the pictures of one test: `screenshots`, `downloads_screenshots`, `swap_screenshots` or
//! `slide_screenshots`. For `screenshots`, `ROMHOP_ONLY=settings-min,widgets` picks pictures by name.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui::{
    App, AppContext as _, HeadlessAppContext, KeyDownEvent, KeyUpEvent, Keystroke, PlatformInput, Window, px, size,
};
use romhop_gui::Ui;
use romhop_gui::platform::NullPlatform;
use romhop_gui::screens::downloads::Action;
use romhop_gui::shell::Shell;
use romhop_gui::theme::{Theme, load_fonts};
use romhop_ui_model::events::{ActivityEvent, UpdateEvent};
use romhop_ui_model::fakes::{FakeLibrary, Fakes, downloads_state, queued_game, sample_roms};
use romhop_ui_model::services::DownloadService;
use romhop_ui_model::services::{SettingsService as _, UpdateInfo};
use romhop_ui_model::vm::conflict::{ConflictRequest, PullConflict};
use romhop_ui_model::vm::toast::TOAST_TTL;
use romhop_ui_model::{
    ActivityKind, AppEvent, Current, DialogRequest, DownloadsState, EntryId, Error, Finished, Halt, Outcome, Phase,
    Problem, QueueEntry, QueuedGame, Remaining, RomsRootIssue, Route,
};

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
            resumes: false,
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

/// `ROMHOP_ONLY` is unset or lists the picture.
fn wanted(name: &str) -> bool {
    std::env::var("ROMHOP_ONLY").map_or(true, |only| only.split(',').any(|n| n.trim() == name))
}

/// The start's toasts are not part of the pictures.
fn let_toasts_expire(cx: &mut HeadlessAppContext) {
    cx.advance_clock(TOAST_TTL);
    cx.run_until_parked();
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
    for s in shots.into_iter().filter(|s| wanted(s.name)) {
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
        let_toasts_expire(&mut cx);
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
        // After the start's toasts are gone, so the info toast is still up.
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
        if !wanted(name) {
            continue;
        }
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

fn game(id: i64, name: &str, platform: &str, size: u64) -> QueuedGame {
    let mut rom = sample_roms().remove(0);
    rom.id = id;
    rom.name = name.into();
    rom.platform_slug = platform.into();
    rom.platform_name = Some(platform.into());
    rom.fs_size_bytes = Some(size);
    queued_game(rom)
}

/// The speed history of the mockups, as five minutes of samples; `stalled`: its end has no download.
fn speeds(stalled: bool) -> Arc<[u64]> {
    let mut values = vec![35, 50, 62, 58, 70, 74, 66, 20, 32, 60, 72, 78, 74, 80, 76, 82, 79, 80];
    if stalled {
        values.drain(..3);
        values.extend([0, 0, 0]);
    }
    let last = values.len() - 1;
    (0..300)
        .map(|i| {
            let at = i as f32 * last as f32 / 299.;
            let (a, b) = (values[at as usize] as f32, values[(at as usize + 1).min(last)] as f32);
            ((a + (b - a) * at.fract()) / 82. * 4_404_019.) as u64
        })
        .collect()
}

/// The queue of the downloads mockups: one game at 62 %, six entries waiting, three finished.
fn mockup_queue() -> DownloadsState {
    let ferry = game(100, "Star Ferry", "PlayStation 2", 2_254_857_830);
    let waiting = [
        game(101, "Frog Quest (USA)", "Game Boy Advance", 8_598_323),
        game(102, "Pixel Harbor", "PlayStation 2", 1_503_238_553),
        game(103, "Turbo Marsh GP", "SNES", 2_202_009),
        game(104, "Quiet Orbit", "Nintendo 64", 33_554_432),
        game(105, "Red Canyon Rally", "PlayStation 2", 2_899_102_924),
    ];
    let mut waiting: Vec<QueueEntry> = waiting.into_iter().map(QueueEntry::Game).collect();
    waiting.insert(
        4,
        QueueEntry::Update {
            version: Some("1.3.0".into()),
        },
    );
    let done = |id, name, outcome, at| Finished {
        game: Arc::new(game(id, name, "SNES", 13_002_342)),
        outcome,
        at: SystemTime::UNIX_EPOCH + Duration::from_secs(at),
    };
    let mut state = downloads_state();
    state.current = Some(Current {
        game: Arc::new(ferry),
        done: 1_398_012_000,
        total: Some(2_254_857_830),
        phase: Phase::Downloading,
        resumes: false,
    });
    state.waiting = waiting.into();
    // Pixel Harbor was stopped half way once.
    state.partials = Arc::new([(102, (629_145_600, Some(1_503_238_553)))].into());
    state.finished = [
        done(201, "Owl Detective", Outcome::Downloaded, 1_800_000_120),
        done(202, "Copper Gears", Outcome::AlreadyLocal, 1_800_000_060),
        done(
            203,
            "Paper Kingdom",
            Outcome::Failed(Arc::new(Error::NotOnServer)),
            1_800_000_000,
        ),
    ]
    .into();
    state.speed.now = 4 << 20;
    state.speed.average = 3_774_874;
    state.speed.peak = 4_404_019;
    state.speed.samples = speeds(false);
    state.remaining = Remaining {
        games: 6,
        bytes: 5_261_334_937,
        exact: true,
        total_time: Some(Duration::from_secs(20 * 60)),
        current_time: Some(Duration::from_secs(190)),
    };
    state
}

/// The queue with nothing running and Star Ferry at the front.
fn halted(halt: Halt) -> DownloadsState {
    let mut state = mockup_queue();
    let current = state.current.take().unwrap();
    let mut waiting = state.waiting.to_vec();
    waiting.insert(0, QueueEntry::Game((*current.game).clone()));
    state.waiting = waiting.into();
    Arc::make_mut(&mut state.partials).insert(current.game.rom.id, (current.done, current.total));
    state.halt = halt;
    state.speed.now = 0;
    state.speed.samples = speeds(true);
    state.remaining.current_time = None;
    state
}

/// One state of the Downloads screen (or of the footer) per picture.
fn downloads_shots() -> Vec<(&'static str, DownloadsState)> {
    // The widest amounts a row can show, on a platform with a long name.
    let widest = {
        let mut state = mockup_queue();
        let mut waiting = state.waiting.to_vec();
        let size = 1_073_637_000;
        let rom = game(
            101,
            "Frog Quest and the Very Long Name of Its Second Island (USA)",
            "Game Boy Advance",
            size,
        );
        waiting[0] = QueueEntry::Game(rom);
        state.waiting = waiting.into();
        Arc::make_mut(&mut state.partials).insert(101, (size, Some(size)));
        state
    };
    let phase = |phase| {
        let mut state = mockup_queue();
        state.current.as_mut().unwrap().phase = phase;
        state
    };
    let problem = |p| halted(Halt::Problem(p));
    let mut unknown = mockup_queue();
    unknown.current.as_mut().unwrap().total = None;
    unknown.remaining.exact = false;
    let mut long = mockup_queue();
    let current = long.current.as_mut().unwrap();
    Arc::make_mut(&mut current.game).rom.name = "A very long game name that goes on and on (Europe) (Rev 2)".into();
    let mut waiting = long.waiting.to_vec();
    if let QueueEntry::Game(g) = &mut waiting[0] {
        g.rom.name = "Another very long game name that never seems to end (USA) (Disc 1 of 3)".into();
        g.rom.platform_name = Some("Super Nintendo Entertainment System".into());
    }
    long.waiting = waiting.into();
    let mut paused_update = halted(Halt::Paused);
    paused_update.waiting = paused_update.waiting[5..].into();
    let mut installing = mockup_queue();
    installing.current = None;
    installing.halt = Halt::InstallingUpdate;
    installing.speed.now = 0;
    installing.waiting = installing.waiting[5..].into();
    // The connection hangs: nothing arrived for the last seconds.
    let mut stalled = mockup_queue();
    stalled.speed.now = 0;
    stalled.speed.samples = speeds(true);
    stalled.remaining.current_time = None;
    let mut finished = mockup_queue();
    finished.current = None;
    finished.waiting = [].into();
    finished.remaining.games = 0;
    finished.run.downloaded = 2;
    finished.run.failed = 1;
    // Long enough for more than four lines on the narrow card.
    let root = std::path::PathBuf::from("/mnt/external/retro-collection/emulation-station/library/all-the-roms");
    vec![
        ("downloading", mockup_queue()),
        ("unknown", unknown),
        ("connecting", phase(Phase::Connecting)),
        ("finishing", phase(Phase::Finishing)),
        ("pausing", phase(Phase::Pausing)),
        ("cancelling", phase(Phase::Cancelling)),
        ("paused", halted(Halt::Paused)),
        ("stalled", stalled),
        ("paused-update", paused_update),
        ("unreachable", problem(Problem::Unreachable)),
        ("token", problem(Problem::TokenRejected)),
        (
            "roms-folder",
            problem(Problem::RomsRoot(RomsRootIssue::NotADirectory {
                root: root.clone(),
                at: root,
            })),
        ),
        ("disk-full", problem(Problem::DiskFull)),
        ("other-server", problem(Problem::OtherServer)),
        ("installing", installing),
        ("finished-only", finished),
        ("empty", downloads_state()),
        ("long-names", long),
        ("widest-size", widest),
    ]
}

#[test]
#[ignore = "writes screenshots; needs a GPU"]
fn downloads_screenshots() {
    let dir = PathBuf::from(std::env::var("ROMHOP_SHOTS").expect("set ROMHOP_SHOTS to an output folder"));
    std::fs::create_dir_all(&dir).unwrap();
    let text = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    cx.update(|cx| {
        load_fonts(cx);
        romhop_gui::widgets::focus::bind_keys(cx);
        cx.set_global(Theme::moss_dark());
    });
    // One shell per window size, both in the same app.
    let windows: Vec<_> = [(1280., 800., ""), (820., 600., "-min")]
        .into_iter()
        .map(|(width, height, suffix)| {
            let (events, rx) = romhop_ui_model::channel();
            let fake = Fakes::new();
            fake.library.downloaded.lock().unwrap().extend([2, 3]);
            let ui = Ui {
                services: fake.services(),
                events,
                platform: Arc::new(NullPlatform),
            };
            cx.update(|cx| cx.set_global(ui.clone()));
            let window = cx
                .open_window(size(px(width), px(height)), |_, cx| {
                    cx.new(|cx| Shell::new(ui, rx, None, cx))
                })
                .unwrap();
            (window, fake, suffix)
        })
        .collect();
    let settle = |cx: &mut HeadlessAppContext| {
        // Past the panel's slide.
        for _ in 0..4 {
            cx.advance_clock(Duration::from_millis(100));
            cx.run_until_parked();
        }
    };
    settle(&mut cx);
    let_toasts_expire(&mut cx);
    settle(&mut cx);
    for (window, fake, suffix) in windows {
        let window: gpui::AnyWindowHandle = window.into();
        let show = |cx: &mut HeadlessAppContext, state: DownloadsState, route: Route, select: bool| {
            fake.downloads.set_state(state);
            cx.update_window(window, |root, window, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                shell.update(cx, |shell, cx| {
                    shell.navigate(route, cx);
                    let selected = if select {
                        sample_roms().into_iter().skip(1).collect()
                    } else {
                        Vec::new()
                    };
                    shell.handle(AppEvent::SelectionChanged(selected), None, cx);
                    let event = AppEvent::Downloads(DownloadService::state(&*fake.downloads));
                    shell.handle(event, Some(window), cx);
                });
            })
            .unwrap();
        };
        let capture = |cx: &mut HeadlessAppContext, name: &str| {
            for _ in 0..3 {
                cx.advance_clock(Duration::from_millis(100));
                cx.run_until_parked();
                cx.update_window(window, |_, window, _| window.refresh()).unwrap();
            }
            let image = cx.capture_screenshot(window).unwrap();
            image.save(dir.join(format!("downloads-{name}{suffix}.png"))).unwrap();
        };
        for (name, state) in downloads_shots() {
            show(&mut cx, state, Route::Downloads, false);
            capture(&mut cx, name);
        }
        // Footer: games selected, and the Library's "Show downloads".
        show(&mut cx, mockup_queue(), Route::Downloads, true);
        capture(&mut cx, "footer-selected");
        show(&mut cx, halted(Halt::Paused), Route::Library, true);
        capture(&mut cx, "footer-paused-selected");
        // Pointer on the "Move to top" of the second row, then wait for its tooltip.
        show(&mut cx, mockup_queue(), Route::Downloads, false);
        capture(&mut cx, "hover");
        let x = if suffix.is_empty() { 1152. } else { 692. };
        cx.update_window(window, |_, window, cx| {
            let position = gpui::point(px(x), px(387.));
            let event = gpui::MouseMoveEvent {
                position,
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::MouseMove(event), cx);
        })
        .unwrap();
        cx.advance_clock(Duration::from_secs(1));
        capture(&mut cx, "hover");
        if suffix.is_empty() {
            cx.update(|cx| cx.set_global(Theme::moss_light()));
            show(&mut cx, mockup_queue(), Route::Downloads, false);
            capture(&mut cx, "light");
            cx.update(|cx| cx.set_global(Theme::moss_dark()));
        }
        // A row taken from the fourth place to the second, then keyboard focus on a row of each list.
        for theme in [Theme::moss_dark(), Theme::moss_light()] {
            let light = theme.bg == Theme::moss_light().bg;
            let name = |shot: &str| format!("{shot}{}", if light { "-light" } else { "" });
            cx.update(|cx| cx.set_global(theme));
            // The list keeps its scroll position: one short enough to reset it, then the queue.
            let mut short = mockup_queue();
            short.waiting = short.waiting[..1].into();
            short.finished = [].into();
            show(&mut cx, short, Route::Downloads, false);
            capture(&mut cx, &name("drag"));
            show(&mut cx, mockup_queue(), Route::Downloads, false);
            // Activating moves the pointer away: before the drag, not after it.
            cx.update_window(window, |_, window, _| window.activate_window())
                .unwrap();
            settle(&mut cx);
            cx.update_window(window, |_, window, cx| {
                drag(window, cx, (300., 467.), (330., 372.));
            })
            .unwrap();
            capture(&mut cx, &name("drag"));
            cx.update_window(window, |_, window, cx| {
                window.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            })
            .unwrap();
            settle(&mut cx);
            // Away from the rows, so none is hovered.
            cx.update_window(window, |_, window, cx| {
                let release = gpui::MouseUpEvent {
                    position: gpui::point(px(5.), px(5.)),
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseUp(release), cx);
                let away = gpui::MouseMoveEvent {
                    position: gpui::point(px(5.), px(5.)),
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseMove(away), cx);
            })
            .unwrap();
            // The drag left the focus on the dragged row: two up is a game in the middle. "Clear" is a tab
            // stop before "Finished" only while its header is drawn.
            for (shot, keys) in [("focus", "up up"), ("focus-finished", "tab")] {
                for key in keys.split_whitespace() {
                    press_key(&mut cx, window, key);
                }
                let on_clear = |cx: &mut HeadlessAppContext| {
                    cx.update_window(window, |root, window, cx| {
                        window.draw(cx).clear(cx);
                        let shell = root.downcast::<Shell>().unwrap();
                        shell.read(cx).downloads.read(cx).ring_on(window).is_none()
                    })
                    .unwrap()
                };
                if on_clear(&mut cx) {
                    press_key(&mut cx, window, "tab");
                }
                capture(&mut cx, &name(shot));
            }
        }
        cx.update(|cx| cx.set_global(Theme::moss_dark()));
    }
}

/// A cover in one color with a band in another, so a doubled or missing one shows.
fn cover(id: i64) -> Vec<u8> {
    let color = |i: i64| {
        image::Rgb([
            (i * 83 % 200) as u8 + 30,
            (i * 47 % 200) as u8 + 30,
            (i * 131 % 200) as u8 + 30,
        ])
    };
    let image = image::RgbImage::from_fn(150, 200, |_, y| color(if y < 60 { id + 3 } else { id }));
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// The mockup queue with more games, so the list scrolls.
fn long_queue() -> DownloadsState {
    let mut state = mockup_queue();
    let mut waiting = state.waiting.to_vec();
    let more = (110..118).map(|id| QueueEntry::Game(game(id, &format!("Another Game {id}"), "SNES", 4_000_000)));
    waiting.extend(more);
    state.waiting = waiting.into();
    state.remaining.games = 14;
    state
}

/// The two games changing places, and the card as drop target.
#[test]
#[ignore = "writes screenshots; needs a GPU"]
fn swap_screenshots() {
    let dir = PathBuf::from(std::env::var("ROMHOP_SHOTS").expect("set ROMHOP_SHOTS to an output folder"));
    std::fs::create_dir_all(&dir).unwrap();
    for (width, height, suffix) in [(1280., 800., ""), (820., 600., "-min")] {
        let text = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        let (events, rx) = romhop_ui_model::channel();
        let fake = Fakes::new();
        fake.downloads.hold.store(true, std::sync::atomic::Ordering::SeqCst);
        fake.library
            .covers
            .lock()
            .unwrap()
            .extend((100..118).map(|id| (id, cover(id))));
        let ui = Ui {
            services: fake.services(),
            events,
            platform: Arc::new(NullPlatform),
        };
        cx.update(|cx| {
            load_fonts(cx);
            romhop_gui::widgets::focus::bind_keys(cx);
            cx.set_global(Theme::moss_dark());
            cx.set_global(ui.clone());
        });
        let window = cx
            .open_window(size(px(width), px(height)), |_, cx| {
                cx.new(|cx| Shell::new(ui, rx, None, cx))
            })
            .unwrap();
        let window: gpui::AnyWindowHandle = window.into();
        let settle = |cx: &mut HeadlessAppContext| {
            for _ in 0..6 {
                cx.advance_clock(Duration::from_millis(100));
                cx.run_until_parked();
                cx.update_window(window, |_, window, _| window.refresh()).unwrap();
            }
        };
        settle(&mut cx);
        let_toasts_expire(&mut cx);
        let show = |cx: &mut HeadlessAppContext, state: DownloadsState| {
            fake.downloads.set_state(state);
            cx.update_window(window, |root, window, cx| {
                let shell = root.downcast::<Shell>().unwrap();
                shell.update(cx, |shell, cx| {
                    shell.navigate(Route::Downloads, cx);
                    let event = AppEvent::Downloads(DownloadService::state(&*fake.downloads));
                    shell.handle(event, Some(window), cx);
                });
            })
            .unwrap();
        };
        // One frame `ms` after the last one.
        let frame = |cx: &mut HeadlessAppContext, ms: u64, name: &str| {
            cx.advance_clock(Duration::from_millis(ms));
            cx.run_until_parked();
            cx.update_window(window, |_, window, _| window.refresh()).unwrap();
            cx.run_until_parked();
            let image = cx.capture_screenshot(window).unwrap();
            image.save(dir.join(format!("swap-{name}{suffix}.png"))).unwrap();
        };
        let act = |cx: &mut HeadlessAppContext, action: Action| {
            cx.update_window(window, |root, _, cx| {
                let view = root.downcast::<Shell>().unwrap().read(cx).downloads.clone();
                view.update(cx, |v, cx| v.act(action, cx));
            })
            .unwrap();
        };
        // Row 4 of the queue.
        let chosen = EntryId::Game(104);
        let percents: &[u64] = if suffix.is_empty() {
            &[0, 15, 30, 50, 70, 85, 100]
        } else {
            &[30, 70]
        };
        for &percent in percents {
            show(&mut cx, long_queue());
            settle(&mut cx);
            act(&mut cx, Action::MoveToTop(chosen));
            // The last frame of the movement is just before its end.
            frame(&mut cx, (percent * 6).min(599), &format!("{percent:03}"));
        }
        frame(&mut cx, 200, "rest");

        // The frame before the click, to compare the list with "015".
        show(&mut cx, long_queue());
        settle(&mut cx);
        frame(&mut cx, 0, "before");

        // The first row partly scrolled out.
        let scroll = |cx: &mut HeadlessAppContext, dy: f32| {
            cx.update_window(window, |_, window, cx| {
                let event = gpui::ScrollEvent {
                    position: gpui::point(px(width / 2.), px(height - 120.)),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(dy))),
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::Scroll(event), cx);
            })
            .unwrap();
        };
        for percent in [0, 50, 85] {
            show(&mut cx, long_queue());
            settle(&mut cx);
            scroll(&mut cx, -60.);
            settle(&mut cx);
            act(&mut cx, Action::MoveToTop(chosen));
            frame(&mut cx, percent * 6, &format!("scrolled-{percent:03}"));
            settle(&mut cx);
            scroll(&mut cx, 60.);
        }

        // The chosen game is done at once: the two go back.
        show(&mut cx, long_queue());
        settle(&mut cx);
        act(&mut cx, Action::MoveToTop(chosen));
        frame(&mut cx, 120, "back-before");
        let mut done = long_queue();
        let mut waiting = done.waiting.to_vec();
        waiting.retain(|e| e.id() != chosen);
        done.waiting = waiting.into();
        let finished = Finished {
            game: Arc::new(game(104, "Quiet Orbit", "Nintendo 64", 33_554_432)),
            outcome: Outcome::Downloaded,
            at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_200),
        };
        done.finished = std::iter::once(finished).chain(done.finished.iter().cloned()).collect();
        show(&mut cx, done);
        frame(&mut cx, 0, "back-000");
        frame(&mut cx, 300, "back-050");

        // Paused: "Move to top".
        show(&mut cx, halted(Halt::Paused));
        settle(&mut cx);
        act(&mut cx, Action::MoveToTop(EntryId::Game(103)));
        frame(&mut cx, 120, "paused-030");
        frame(&mut cx, 600, "paused-rest");

        // A second swap during the first.
        show(&mut cx, long_queue());
        settle(&mut cx);
        act(&mut cx, Action::MoveToTop(chosen));
        frame(&mut cx, 100, "second-000-before");
        act(&mut cx, Action::MoveToTop(EntryId::Game(101)));
        frame(&mut cx, 0, "second-000");
        frame(&mut cx, 120, "second-030");

        // Asked for while unpacking, and the rise when its turn comes.
        let mut unpacking = long_queue();
        unpacking.current.as_mut().unwrap().phase = Phase::Finishing;
        show(&mut cx, unpacking.clone());
        settle(&mut cx);
        act(&mut cx, Action::MoveToTop(chosen));
        frame(&mut cx, 500, "starts-next");
        let mut after = long_queue();
        let mut waiting = after.waiting.to_vec();
        waiting.retain(|e| e.id() != chosen);
        waiting.insert(0, QueueEntry::Game(game(104, "Quiet Orbit", "Nintendo 64", 33_554_432)));
        after.waiting = waiting.into();
        let done = Finished {
            game: after.current.take().unwrap().game,
            outcome: Outcome::Downloaded,
            at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_200),
        };
        after.finished = std::iter::once(done).chain(after.finished.iter().cloned()).collect();
        show(&mut cx, after);
        frame(&mut cx, 0, "rise-000");
        frame(&mut cx, 100, "rise-025");
        frame(&mut cx, 180, "rise-070");

        // A row held over the card: its upper and its lower half.
        for (name, y) in [("drop-upper", 180.), ("drop-lower", 255.)] {
            show(&mut cx, long_queue());
            settle(&mut cx);
            cx.update_window(window, |_, window, _| window.activate_window())
                .unwrap();
            settle(&mut cx);
            cx.update_window(window, |_, window, cx| drag(window, cx, (300., 427.), (330., y)))
                .unwrap();
            frame(&mut cx, 0, name);
            if name == "drop-lower" {
                cx.update_window(window, |_, window, cx| {
                    let release = gpui::MouseUpEvent {
                        position: gpui::point(px(330.), px(y)),
                        ..Default::default()
                    };
                    window.dispatch_event(PlatformInput::MouseUp(release), cx);
                })
                .unwrap();
                frame(&mut cx, 0, "dropped-000");
                frame(&mut cx, 120, "dropped-030");
            }
            cx.update_window(window, |_, window, cx| {
                window.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
                let release = gpui::MouseUpEvent {
                    position: gpui::point(px(5.), px(5.)),
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseUp(release), cx);
            })
            .unwrap();
            settle(&mut cx);
        }

        // The light theme.
        cx.update(|cx| cx.set_global(Theme::moss_light()));
        show(&mut cx, long_queue());
        settle(&mut cx);
        act(&mut cx, Action::MoveToTop(chosen));
        frame(&mut cx, 120, "light-030");
        frame(&mut cx, 160, "light-070");
    }
}

fn press_key(cx: &mut HeadlessAppContext, window: gpui::AnyWindowHandle, key: &'static str) {
    let key = Keystroke::parse(key).unwrap();
    cx.update_window(window, |_, window, cx| window.dispatch_keystroke(key, cx))
        .unwrap();
    cx.advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
}

fn drag(window: &mut Window, cx: &mut App, from: (f32, f32), to: (f32, f32)) {
    let at = |(x, y): (f32, f32)| gpui::point(px(x), px(y));
    let down = gpui::MouseDownEvent {
        position: at(from),
        button: gpui::MouseButton::Left,
        click_count: 1,
        ..Default::default()
    };
    window.dispatch_event(PlatformInput::MouseDown(down), cx);
    for position in [(from.0, from.1 - 8.), to] {
        window.draw(cx).clear(cx);
        let moved = gpui::MouseMoveEvent {
            position: at(position),
            pressed_button: Some(gpui::MouseButton::Left),
            ..Default::default()
        };
        window.dispatch_event(PlatformInput::MouseMove(moved), cx);
    }
}

/// The Downloads panel on its way out of the footer and back, and the footer as a click area.
#[test]
#[ignore = "writes screenshots; needs a GPU"]
fn slide_screenshots() {
    let dir = PathBuf::from(std::env::var("ROMHOP_SHOTS").expect("set ROMHOP_SHOTS to an output folder"));
    std::fs::create_dir_all(&dir).unwrap();
    for (width, height, suffix) in [(1280., 800., ""), (820., 600., "-min")] {
        let text = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        let (events, rx) = romhop_ui_model::channel();
        let fake = Fakes::new();
        fake.downloads.hold.store(true, std::sync::atomic::Ordering::SeqCst);
        fake.library
            .covers
            .lock()
            .unwrap()
            .extend((100..118).map(|id| (id, cover(id))));
        fake.downloads.set_state(mockup_queue());
        let ui = Ui {
            services: fake.services(),
            events,
            platform: Arc::new(NullPlatform),
        };
        cx.update(|cx| {
            load_fonts(cx);
            romhop_gui::widgets::focus::bind_keys(cx);
            cx.set_global(Theme::moss_dark());
            cx.set_global(ui.clone());
        });
        let window = cx
            .open_window(size(px(width), px(height)), |_, cx| {
                cx.new(|cx| Shell::new(ui, rx, None, cx))
            })
            .unwrap();
        let window: gpui::AnyWindowHandle = window.into();
        let settle = |cx: &mut HeadlessAppContext| {
            for _ in 0..6 {
                cx.advance_clock(Duration::from_millis(100));
                cx.run_until_parked();
                cx.update_window(window, |_, window, _| window.refresh()).unwrap();
            }
        };
        let frame = |cx: &mut HeadlessAppContext, ms: u64, name: &str| {
            cx.advance_clock(Duration::from_millis(ms));
            cx.run_until_parked();
            cx.update_window(window, |_, window, _| window.refresh()).unwrap();
            cx.run_until_parked();
            let image = cx.capture_screenshot(window).unwrap();
            image.save(dir.join(format!("slide-{name}{suffix}.png"))).unwrap();
        };
        let go = |cx: &mut HeadlessAppContext, route: Route| {
            cx.update_window(window, |root, _, cx| {
                root.downcast::<Shell>()
                    .unwrap()
                    .update(cx, |shell, cx| shell.navigate(route, cx));
            })
            .unwrap();
            cx.update_window(window, |_, window, _| window.refresh()).unwrap();
        };
        settle(&mut cx);
        cx.update_window(window, |root, window, cx| {
            let rom = sample_roms().remove(0);
            root.downcast::<Shell>().unwrap().update(cx, |shell, cx| {
                shell.handle(AppEvent::RomFocused(rom), Some(window), cx)
            });
        })
        .unwrap();
        settle(&mut cx);
        let_toasts_expire(&mut cx);
        settle(&mut cx);
        // The footer's download part under the pointer.
        cx.update_window(window, |_, window, cx| {
            let position = gpui::point(px(150.), px(height - 32.));
            let event = gpui::MouseMoveEvent {
                position,
                ..Default::default()
            };
            window.dispatch_event(gpui::PlatformInput::MouseMove(event), cx);
        })
        .unwrap();
        frame(&mut cx, 0, "footer-hover");
        go(&mut cx, Route::Downloads);
        if suffix.is_empty() {
            for (percent, ms) in [(0, 0), (25, 87), (50, 88), (75, 87), (100, 88)] {
                frame(&mut cx, ms, &format!("open-{percent:03}"));
            }
            go(&mut cx, Route::Settings);
            frame(&mut cx, 125, "close-050");
        } else {
            frame(&mut cx, 175, "open-050");
        }
    }
}
