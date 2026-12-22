use romhop_ui_model::events::UploadEvent;
use romhop_ui_model::services::UploadCandidate;
use romhop_ui_model::vm::menu::Move;
use romhop_ui_model::vm::upload::{Body, Outcome, Phase, Tone, UploadVm, amounts, list_height, upload_label};

fn cand(name: &str, slug: &str, plat: &str, uploaded: bool) -> UploadCandidate {
    UploadCandidate {
        game_name: name.into(),
        platform_slug: slug.into(),
        platform_name: plat.into(),
        already_uploaded: uploaded,
    }
}

fn sample() -> UploadVm {
    UploadVm::new(vec![
        cand("Zelda", "snes", "Super Nintendo", false),
        cand("Contra", "nes", "NES", false),
        cand("Mario", "snes", "Super Nintendo", true),
    ])
}

fn item(vm: &mut UploadVm, index: usize, name: &str) {
    vm.apply(&UploadEvent::ItemStarted {
        index,
        total: 2,
        game_name: name.into(),
    });
}

fn message(vm: &mut UploadVm, is_error: bool, text: &str) {
    vm.apply(&UploadEvent::Message {
        is_error,
        message: text.into(),
    });
}

fn finish(vm: &mut UploadVm, cancelled: bool) {
    vm.apply(&UploadEvent::BatchFinished { cancelled });
}

#[test]
fn filter_selection_and_rows() {
    let mut vm = sample();
    assert_eq!(
        vm.platforms(),
        vec![("nes".into(), "NES".into()), ("snes".into(), "Super Nintendo".into())]
    );
    assert_eq!((vm.row_note(2), vm.row_disabled(2)), ("In RomM", true));
    vm.click(2, false);
    assert!(!vm.is_checked(2), "already uploaded cannot be checked");
    assert!(!vm.can_start() && !vm.can_clear());

    vm.set_platform(Some("snes".into()));
    assert_eq!(vm.visible(), vec![0, 2]);
    vm.set_all_visible(true);
    assert!(vm.is_checked(0) && !vm.is_checked(1) && !vm.is_checked(2));
    vm.set_platform(Some("nes".into()));
    assert!(!vm.can_clear(), "the checked row is hidden");
    assert!(vm.can_start(), "it still uploads");
    vm.set_platform(None);
    vm.set_all_visible(false);
    assert!(vm.checked().is_empty());
}

#[test]
fn cursor_moves_toggles_and_selects_a_range() {
    let mut vm = sample();
    vm.toggle_cursor(false);
    vm.move_cursor(Move::End);
    vm.move_cursor(Move::Down);
    assert_eq!(vm.cursor(), 2);
    vm.move_cursor(Move::Up);
    vm.toggle_cursor(true);
    assert!(vm.is_checked(0) && vm.is_checked(1));
    vm.move_cursor(Move::Home);
    vm.move_cursor(Move::Up);
    assert_eq!(vm.cursor(), 0);
}

#[test]
fn body_states() {
    let mut vm = UploadVm::default();
    assert_eq!(vm.body(), Body::Loading);
    vm.load(Err("no folder".into()), false, false);
    assert_eq!(vm.body(), Body::NotLoaded("Local games not loaded: no folder".into()));

    let all = Body::Nothing("Every local game is already in RomM.");
    assert_eq!(UploadVm::new(vec![]).body(), all);
    assert_eq!(UploadVm::new(vec![cand("a", "gb", "GB", true)]).body(), all);
    let mut vm = UploadVm::default();
    vm.load(Ok(vec![]), false, true);
    assert_eq!(vm.body(), Body::Nothing("No games found in your ROMs folder."));

    let mut vm = UploadVm::default();
    vm.load(Ok(vec![cand("a", "gb", "GB", false)]), true, false);
    assert_eq!(vm.body(), Body::List);
    assert!(vm.notice().unwrap().starts_with("The last upload was interrupted"));
    vm.click(0, false);
    vm.start().unwrap();
    assert_eq!(vm.notice(), None);
}

#[test]
fn running_batch_locks_the_list_and_uploaded_games_change() {
    let mut vm = sample();
    assert_eq!(vm.start(), None);
    vm.click(0, false);
    vm.click(1, false);
    assert_eq!(upload_label(vm.checked().len()), "Upload 2 games");
    assert_eq!(vm.start().unwrap().len(), 2);
    assert_eq!(vm.start(), None, "no second batch");
    assert!(vm.row_disabled(0) && !vm.can_select_all() && !vm.can_clear());
    vm.click(0, false);
    assert!(vm.is_checked(0), "rows are locked");

    vm.apply(&UploadEvent::BatchStarted { total: 2 });
    assert_eq!(vm.batch().progress().unwrap().label, "Starting upload\u{2026}");
    item(&mut vm, 1, "Zelda");
    vm.apply(&UploadEvent::Progress {
        game_name: "Zelda".into(),
        sent: 50,
        total: 200,
    });
    let p = vm.batch().progress().unwrap();
    assert_eq!(
        (p.label.as_str(), p.amounts.as_str(), p.fraction),
        ("1/2 Zelda", "50 / 200 B \u{b7} 25%", 0.25)
    );
    message(&mut vm, false, "Uploaded Zelda (1 file(s))");
    assert_eq!((vm.row_note(0), vm.is_checked(0)), ("In RomM", false));
    item(&mut vm, 2, "Contra");
    message(&mut vm, false, "Uploaded Contra (1 file(s))");
    finish(&mut vm, false);
    assert_eq!(
        vm.batch().outcome(),
        Some(Outcome {
            tone: Tone::Ok,
            text: "2 games uploaded".into(),
            reason: None
        })
    );
    assert_eq!(upload_label(vm.checked().len()), "Upload");
    assert_eq!(vm.body(), Body::List, "the result stays when nothing is left");
}

#[test]
fn failed_and_stopped_batches_keep_the_rest_checked() {
    let mut vm = sample();
    vm.click(0, false);
    vm.click(1, false);
    vm.start();
    item(&mut vm, 1, "Zelda");
    message(&mut vm, true, "disk full");
    item(&mut vm, 2, "Contra");
    message(&mut vm, false, "Uploaded Contra (1 file(s))");
    finish(&mut vm, false);
    let out = vm.batch().outcome().unwrap();
    assert_eq!(
        (out.tone, out.text.as_str(), out.reason.as_deref()),
        (Tone::Error, "1 failed, 1 uploaded", Some("disk full"))
    );
    assert!(vm.is_checked(0) && !vm.is_checked(1));
    assert_eq!(upload_label(vm.checked().len()), "Upload 1 game");
    // The service error after its own `BatchFinished` is the better reason; a second finish is ignored.
    message(&mut vm, true, "session lost");
    finish(&mut vm, true);
    assert_eq!(vm.batch().outcome().unwrap().reason.as_deref(), Some("session lost"));

    vm.start().unwrap();
    item(&mut vm, 1, "Zelda");
    vm.stop();
    assert_eq!(vm.batch().phase(), Phase::Stopping);
    assert!(vm.batch().is_running() && !vm.can_start());
    finish(&mut vm, true);
    let out = vm.batch().outcome().unwrap();
    assert_eq!((out.tone, out.text.as_str()), (Tone::Dim, "Upload stopped"));
    assert!(vm.is_checked(0) && vm.can_start());
}

#[test]
fn sizes_and_amounts() {
    assert_eq!(amounts(1_258_292, 4_194_304), "1.2 / 4.0 MB \u{b7} 30%");
    assert_eq!(amounts(512, 4_194_304), "512 B / 4.0 MB \u{b7} 0%");
    assert_eq!(amounts(0, 0), "0 / 0 B \u{b7} 100%");
    assert!(list_height(520., 800., 40.) > list_height(520., 600., 40.));
    assert_eq!(list_height(520., 100., 40.), 84.);
}
