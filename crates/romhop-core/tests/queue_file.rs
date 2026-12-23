use romhop_core::Rom;
use romhop_core::download_manager::{EntryId, QueueEntry, QueueFile, QueuedGame};
use serde_json::{Value, json};

const SERVER: &str = "http://romm.example.com";

fn rom(id: i64, name: &str) -> Rom {
    Rom {
        id,
        name: name.into(),
        platform_slug: "gba".into(),
        fs_name: format!("{name}.gba"),
        fs_name_no_ext: name.into(),
        ..Default::default()
    }
}

fn game(server: &str, rom: Rom) -> QueueEntry {
    QueueEntry::Game(QueuedGame {
        server: server.into(),
        rom,
        needs_lookup: false,
    })
}

fn update(version: Option<&str>) -> QueueEntry {
    QueueEntry::Update {
        version: version.map(str::to_owned),
    }
}

fn load_text(text: &str, library: Option<&[Rom]>) -> QueueFile {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("download_queue.json");
    std::fs::write(&path, text).unwrap();
    QueueFile::load(&path, SERVER, library)
}

#[test]
fn entries_are_identified_by_game_id_or_as_the_update() {
    assert_eq!(game(SERVER, rom(7, "A")).id(), EntryId::Game(7));
    assert_eq!(update(None).id(), EntryId::Update);
}

#[test]
fn round_trip_keeps_order_paused_and_versions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data/download_queue.json");
    let full = Rom {
        url_cover: Some("/cover.png".into()),
        platform_name: Some("Game Boy Advance".into()),
        regions: vec!["USA".into()],
        fs_size_bytes: Some(42),
        ..rom(2, "B")
    };
    for paused in [true, false] {
        let file = QueueFile {
            paused,
            entries: vec![
                game(SERVER, full.clone()),
                update(Some("1.3.0")),
                game("http://other.example.com", rom(1, "A")),
                update(None),
                QueueEntry::Game(QueuedGame {
                    server: SERVER.into(),
                    rom: Rom {
                        id: 3,
                        name: "C".into(),
                        ..Default::default()
                    },
                    needs_lookup: true,
                }),
            ],
        };
        file.save(&path).unwrap();
        // Another current server and a library MUST NOT change what the file says.
        let library = [rom(3, "From library")];
        assert_eq!(QueueFile::load(&path, "http://new.example.com", Some(&library)), file);
    }
}

#[test]
fn file_has_the_documented_shape() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("download_queue.json");
    let r = rom(1, "A");
    let file = QueueFile {
        paused: false,
        entries: vec![game(SERVER, r.clone()), update(Some("1.3.0"))],
    };
    file.save(&path).unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        written,
        json!({"version": 2, "paused": false, "items": [
            {"game": {"server": SERVER, "rom": serde_json::to_value(&r).unwrap()}},
            {"update": {"version": "1.3.0"}}
        ]})
    );
}

#[test]
fn needs_lookup_is_written_when_true() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("download_queue.json");
    let file = QueueFile {
        paused: false,
        entries: vec![QueueEntry::Game(QueuedGame {
            server: SERVER.into(),
            rom: rom(1, "A"),
            needs_lookup: true,
        })],
    };
    file.save(&path).unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(written["items"][0]["game"]["needs_lookup"], json!(true));
}

#[test]
fn beta_format_gets_details_from_the_library() {
    let library = [rom(2, "Other"), rom(1, "A")];
    let file = load_text(r#"[{"Rom":{"rom_id":1,"name":"A"}},"UpdateBarrier"]"#, Some(&library));
    assert_eq!(
        file,
        QueueFile {
            paused: false,
            entries: vec![game(SERVER, rom(1, "A")), update(None)],
        }
    );
}

#[test]
fn beta_game_missing_in_the_library_needs_lookup() {
    let expected = QueueEntry::Game(QueuedGame {
        server: SERVER.into(),
        rom: Rom {
            id: 1,
            name: "A".into(),
            ..Default::default()
        },
        needs_lookup: true,
    });
    let library = [rom(2, "Other")];
    for library in [None, Some(&library[..])] {
        let file = load_text(r#"[{"Rom":{"rom_id":1,"name":"A"}}]"#, library);
        assert_eq!(file.entries, std::slice::from_ref(&expected));
    }
}

#[test]
fn one_broken_item_does_not_drop_the_others() {
    let file = load_text(
        r#"{"version": 2, "paused": true, "items": [
            {"game": {"server": "http://romm.example.com", "rom": {"id": 1}}},
            {"game": {"server": "http://romm.example.com", "rom": {"name": "no id"}}},
            {"game": {"server": "http://romm.example.com", "rom": {"id": null}}},
            {"game": {"server": "http://romm.example.com", "rom": {"id": 4, "regions": "USA"}}},
            {"game": {"rom": {"id": 5}}},
            {"upload": {}},
            "nonsense",
            {"update": {}}
        ]}"#,
        None,
    );
    let only_id = Rom {
        id: 1,
        ..Default::default()
    };
    assert!(file.paused);
    assert_eq!(file.entries, [game(SERVER, only_id), update(None)]);

    let file = load_text(
        r#"[{"Rom":{"name":"no id"}},"Nonsense",{"Rom":{"rom_id":2,"name":"B"}}]"#,
        None,
    );
    assert_eq!(
        file.entries.iter().map(QueueEntry::id).collect::<Vec<_>>(),
        [EntryId::Game(2)]
    );
}

#[test]
fn older_or_partial_game_data_still_loads() {
    // Lists and flags a later version added are absent, or null.
    let file = load_text(
        r#"{"version": 2, "items": [{"game": {"server": "http://romm.example.com",
            "rom": {"id": 1, "name": "A", "platform_slug": "gba", "fs_name": "A.gba",
                    "fs_name_no_ext": "A", "tags": null, "added_later": 1}}}]}"#,
        None,
    );
    assert!(!file.paused);
    assert_eq!(file.entries, [game(SERVER, rom(1, "A"))]);
}

#[test]
fn missing_or_corrupt_file_is_an_empty_queue() {
    let dir = tempfile::tempdir().unwrap();
    let missing = QueueFile::load(&dir.path().join("nope.json"), SERVER, None);
    assert_eq!(missing, QueueFile::default());
    for text in [
        "",
        "{not json",
        // What a power loss can leave.
        "\0\0\0\0",
        r#"{"version": 2, "paused": true, "items": [{"upd"#,
        "7",
        r#"{"items": [{"update": {}}]}"#,
        r#"{"version": 3, "paused": true, "items": [{"update": {}}]}"#,
        r#"{"version": 2, "paused": true}"#,
    ] {
        assert_eq!(load_text(text, None).entries, [], "{text:?}");
    }
}
