use std::io::Cursor;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use romhop_core::Error;
use romhop_core::romm_client::RommClient;
use romhop_core::romm_saves::RemoteFile;

type Reply = tiny_http::Response<Cursor<Vec<u8>>>;

/// What the one-shot fake server saw on the request.
struct Seen {
    method: String,
    /// Path plus query string, as sent.
    url: String,
    auth: Option<String>,
    body: Vec<u8>,
}

/// One-shot in-process HTTP server on 127.0.0.1. Answers the first request with `reply`
/// and reports what it received on the returned channel.
fn serve(reply: impl FnOnce() -> Reply + Send + 'static) -> (String, Receiver<Seen>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut req = server.recv().unwrap();
        let auth = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .map(|h| h.value.as_str().to_string());
        let mut body = Vec::new();
        req.as_reader().read_to_end(&mut body).unwrap();
        tx.send(Seen {
            method: req.method().to_string(),
            url: req.url().to_string(),
            auth,
            body,
        })
        .unwrap();
        req.respond(reply()).unwrap();
    });
    (base, rx)
}

fn client(base: &str, token: &str) -> RommClient {
    RommClient::new(base, token)
}

fn ok_json(text: &str) -> impl FnOnce() -> Reply {
    let bytes = text.as_bytes().to_vec();
    move || tiny_http::Response::from_data(bytes)
}

#[test]
fn list_saves_parses_rows_and_sends_rom_id_and_token() {
    let json = r#"[
        {"id": 7, "file_name": "Zelda.srm", "emulator": "snes9x", "updated_at": "2026-01-02T03:04:05Z"},
        {"id": 8, "file_name": "Bare.srm", "emulator": null, "updated_at": null}
    ]"#;
    let (base, rx) = serve(ok_json(json));

    let saves = client(&base, "tok").list_saves(42).unwrap();
    assert_eq!(
        saves,
        vec![
            RemoteFile {
                id: 7,
                file_name: "Zelda.srm".into(),
                emulator: Some("snes9x".into()),
                updated_at: Some("2026-01-02T03:04:05Z".into()),
            },
            RemoteFile {
                id: 8,
                file_name: "Bare.srm".into(),
                emulator: None,
                updated_at: None
            },
        ]
    );
    let seen = rx.recv().unwrap();
    assert_eq!(seen.method, "GET");
    assert_eq!(seen.url, "/api/saves?rom_id=42");
    assert_eq!(seen.auth.as_deref(), Some("Bearer tok"));
}

#[test]
fn list_states_hits_states_endpoint() {
    let (base, rx) = serve(ok_json(r#"[{"id": 3, "file_name": "x.state1"}]"#));

    let states = client(&base, "").list_states(5).unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].file_name, "x.state1");
    assert_eq!(states[0].emulator, None);
    assert_eq!(rx.recv().unwrap().url, "/api/states?rom_id=5");
}

#[test]
fn list_saves_invalid_json_is_json_error() {
    let (base, _rx) = serve(ok_json("not json"));

    match client(&base, "").list_saves(1) {
        Err(Error::Json(_)) => {}
        other => panic!("expected Json error, got {other:?}"),
    }
}

#[test]
fn upload_save_posts_multipart_save_file_with_emulator_query() {
    let (base, rx) = serve(|| tiny_http::Response::from_data(b"{}".to_vec()));

    client(&base, "tok")
        .upload_save(9, Some("snes9x"), "Zelda.srm", b"SAVEBYTES")
        .unwrap();

    let seen = rx.recv().unwrap();
    assert_eq!(seen.method, "POST");
    assert_eq!(seen.url, "/api/saves?rom_id=9&emulator=snes9x");
    assert_eq!(seen.auth.as_deref(), Some("Bearer tok"));
    let body = String::from_utf8_lossy(&seen.body).into_owned();
    assert!(
        body.contains("name=\"saveFile\"; filename=\"Zelda.srm\""),
        "body was {body:?}"
    );
    assert!(
        body.contains("Content-Type: application/octet-stream"),
        "body was {body:?}"
    );
    assert!(body.contains("SAVEBYTES"), "body was {body:?}");
}

#[test]
fn upload_state_posts_to_states_with_state_file_field() {
    let (base, rx) = serve(|| tiny_http::Response::from_data(b"{}".to_vec()));

    client(&base, "")
        .upload_state(9, Some("mgba"), "x.state1", b"STATE")
        .unwrap();

    let seen = rx.recv().unwrap();
    assert_eq!(seen.url, "/api/states?rom_id=9&emulator=mgba");
    let body = String::from_utf8_lossy(&seen.body).into_owned();
    assert!(
        body.contains("name=\"stateFile\"; filename=\"x.state1\""),
        "body was {body:?}"
    );
    assert!(body.contains("STATE"), "body was {body:?}");
}

#[test]
fn upload_omits_emulator_query_when_none_or_empty() {
    let (base, rx) = serve(|| tiny_http::Response::from_data(b"{}".to_vec()));
    client(&base, "")
        .upload_save(9, None, "a.srm", b"x")
        .unwrap();
    assert_eq!(rx.recv().unwrap().url, "/api/saves?rom_id=9");

    let (base, rx) = serve(|| tiny_http::Response::from_data(b"{}".to_vec()));
    client(&base, "")
        .upload_save(9, Some(""), "a.srm", b"x")
        .unwrap();
    assert_eq!(rx.recv().unwrap().url, "/api/saves?rom_id=9");
}

#[test]
fn upload_non_2xx_is_http_error_with_body_snippet() {
    let (base, _rx) =
        serve(|| tiny_http::Response::from_data(b"forbidden here".to_vec()).with_status_code(403));

    match client(&base, "").upload_save(1, None, "a.srm", b"x") {
        Err(Error::Http { status, body }) => {
            assert_eq!(status, 403);
            assert!(body.contains("forbidden here"), "body was {body:?}");
        }
        other => panic!("expected Http error, got {other:?}"),
    }
}

#[test]
fn download_save_content_returns_body_from_content_path() {
    let (base, rx) = serve(|| tiny_http::Response::from_data(b"RAW".to_vec()));

    let bytes = client(&base, "").download_save_content(77).unwrap();
    assert_eq!(bytes, b"RAW");
    assert_eq!(rx.recv().unwrap().url, "/api/saves/77/content");
}

#[test]
fn download_state_content_returns_body_from_content_path() {
    let (base, rx) = serve(|| tiny_http::Response::from_data(b"ST".to_vec()));

    let bytes = client(&base, "").download_state_content(12).unwrap();
    assert_eq!(bytes, b"ST");
    assert_eq!(rx.recv().unwrap().url, "/api/states/12/content");
}

#[test]
fn download_404_is_http_error_status_404() {
    // pull counts a 404 as an orphan, so the status must survive as Error::Http.
    let (base, _rx) =
        serve(|| tiny_http::Response::from_data(b"gone".to_vec()).with_status_code(404));

    match client(&base, "").download_save_content(1) {
        Err(Error::Http { status, .. }) => assert_eq!(status, 404),
        other => panic!("expected Http 404, got {other:?}"),
    }
}
