use romhop_ui_model::events::UploadEvent;
use romhop_ui_model::services::UploadCandidate;
use romhop_ui_model::vm::upload::UploadVm;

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

#[test]
fn platforms_distinct_sorted_by_name() {
    let vm = sample();
    assert_eq!(
        vm.platforms(),
        vec![("nes".into(), "NES".into()), ("snes".into(), "Super Nintendo".into())]
    );
}

#[test]
fn filter_narrows_visible_and_none_shows_all() {
    let mut vm = sample();
    assert_eq!(vm.visible(), vec![0, 1, 2]);
    vm.set_platform(Some("snes".into()));
    assert_eq!(vm.visible(), vec![0, 2]);
    vm.set_platform(Some("nes".into()));
    assert_eq!(vm.visible(), vec![1]);
    vm.set_platform(None);
    assert_eq!(vm.visible(), vec![0, 1, 2]);
}

#[test]
fn already_uploaded_cannot_be_checked() {
    let mut vm = sample();
    vm.toggle(2);
    assert!(!vm.is_checked(2));
    vm.toggle(0);
    assert!(vm.is_checked(0));
    vm.toggle(0);
    assert!(!vm.is_checked(0));
}

#[test]
fn select_all_only_touches_visible_and_skips_uploaded() {
    let mut vm = sample();
    vm.set_platform(Some("snes".into()));
    vm.set_all_visible(true);
    assert!(vm.is_checked(0));
    assert!(!vm.is_checked(2), "already uploaded stays unchecked");
    assert!(!vm.is_checked(1), "hidden row untouched");
    vm.set_all_visible(false);
    assert!(!vm.is_checked(0));
}

#[test]
fn checked_spans_filter_and_can_start_needs_selection() {
    let mut vm = sample();
    assert!(!vm.can_start());
    vm.toggle(0);
    vm.toggle(1);
    vm.set_platform(Some("nes".into()));
    let names: Vec<String> = vm.checked().into_iter().map(|c| c.game_name).collect();
    assert_eq!(names, vec!["Zelda".to_string(), "Contra".to_string()]);
    assert!(vm.can_start());
}

#[test]
fn events_drive_running_state_and_status() {
    let mut vm = sample();
    vm.toggle(0);
    assert_eq!(vm.status_label(), "1 selected");
    vm.apply(&UploadEvent::BatchStarted { total: 1 });
    assert!(!vm.can_start(), "no start while running");
    vm.apply(&UploadEvent::ItemStarted {
        index: 1,
        total: 1,
        game_name: "Zelda".into(),
    });
    assert_eq!(vm.status_label(), "Uploading Zelda (1/1)\u{2026}");
    vm.apply(&UploadEvent::Progress {
        game_name: "Zelda".into(),
        sent: 50,
        total: 200,
    });
    assert_eq!(vm.status_label(), "Zelda (1/1) \u{b7} 50 B / 200 B \u{b7} 25%");
    vm.apply(&UploadEvent::Message {
        is_error: true,
        message: "boom".into(),
    });
    assert_eq!(vm.status_label(), "Error: boom");
    vm.apply(&UploadEvent::BatchFinished { cancelled: true });
    assert_eq!(vm.status_label(), "Upload cancelled");
    assert!(vm.can_start());
}

#[test]
fn zero_total_progress_reads_as_done() {
    let mut vm = sample();
    vm.apply(&UploadEvent::Progress {
        game_name: "Empty".into(),
        sent: 0,
        total: 0,
    });
    assert_eq!(vm.status_label(), "Empty \u{b7} 0 B / 0 B \u{b7} 100%");
}
