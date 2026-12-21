use std::io::{Cursor, Read};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use romhop_core::Error;
use romhop_core::romm_client::RommClient;

type Reply = tiny_http::Response<Cursor<Vec<u8>>>;

/// What the one-shot fake server saw on the request.
struct Seen {
    path: String,
    auth: Option<String>,
}

/// One-shot in-process HTTP server on 127.0.0.1. Answers the first request with `reply`,
/// reports the request path and Authorization header on the returned channel.
fn serve(reply: impl FnOnce() -> Reply + Send + 'static) -> (String, Receiver<Seen>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let req = server.recv().unwrap();
        let auth = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .map(|h| h.value.as_str().to_string());
        tx.send(Seen {
            path: req.url().to_string(),
            auth,
        })
        .unwrap();
        req.respond(reply()).unwrap();
    });
    (base, rx)
}

fn client(base: &str, token: &str) -> RommClient {
    RommClient::new(base, token)
}

#[test]
fn stream_reports_content_length_and_yields_every_byte() {
    let body = vec![b'Z'; 2500];
    let sent = body.clone();
    let (base, rx) = serve(move || tiny_http::Response::from_data(sent));

    let mut stream = client(&base, "").stream_rom_content(9, "g.3ds").unwrap();
    assert_eq!(stream.total, Some(2500));
    let mut got = Vec::new();
    stream.reader.read_to_end(&mut got).unwrap();
    assert_eq!(got, body);
    assert_eq!(rx.recv().unwrap().path, "/api/roms/9/content/g.3ds");
}

#[test]
fn stream_total_is_none_without_content_length() {
    // Response::new with no data length makes tiny_http send chunked encoding: no Content-Length.
    let (base, _rx) = serve(|| {
        tiny_http::Response::new(
            tiny_http::StatusCode(200),
            vec![],
            Cursor::new(b"ab".to_vec()),
            None,
            None,
        )
    });

    let mut stream = client(&base, "").stream_rom_content(1, "x").unwrap();
    assert_eq!(stream.total, None);
    let mut got = Vec::new();
    stream.reader.read_to_end(&mut got).unwrap();
    assert_eq!(got, b"ab");
}

#[test]
fn stream_percent_encodes_out_name_like_python_quote() {
    // Python quote(s, safe=''): space and slash encoded, `-._~` and alphanumerics literal.
    let (base, rx) = serve(|| tiny_http::Response::from_data(Vec::new()));

    client(&base, "").stream_rom_content(9, "a b/c-1.~_z").unwrap();
    assert_eq!(rx.recv().unwrap().path, "/api/roms/9/content/a%20b%2Fc-1.~_z");
}

#[test]
fn stream_sends_bearer_token() {
    let (base, rx) = serve(|| tiny_http::Response::from_data(Vec::new()));

    client(&base, "tok").stream_rom_content(1, "x").unwrap();
    assert_eq!(rx.recv().unwrap().auth.as_deref(), Some("Bearer tok"));
}

#[test]
fn stream_non_2xx_is_http_error_with_body_snippet() {
    let (base, _rx) = serve(|| tiny_http::Response::from_data(b"no such rom".to_vec()).with_status_code(404));

    match client(&base, "").stream_rom_content(1, "x") {
        Err(Error::Http { status, body }) => {
            assert_eq!(status, 404);
            assert!(body.contains("no such rom"), "body was {body:?}");
        }
        Err(other) => panic!("expected Http error, got {other:?}"),
        Ok(_) => panic!("expected error on 404"),
    }
}

#[test]
fn download_cover_returns_whole_body_for_relative_url() {
    let png = vec![0x89, b'P', b'N', b'G'];
    let sent = png.clone();
    let (base, rx) = serve(move || tiny_http::Response::from_data(sent));

    let bytes = client(&base, "").download_cover("/assets/covers/1.png").unwrap();
    assert_eq!(bytes, png);
    assert_eq!(rx.recv().unwrap().path, "/assets/covers/1.png");
}

#[test]
fn download_cover_accepts_body_above_default_10_mib_cap() {
    let big = vec![0u8; 11 << 20];
    let len = big.len();
    let (base, _rx) = serve(move || tiny_http::Response::from_data(big));

    let bytes = client(&base, "").download_cover("/assets/covers/big.png").unwrap();
    assert_eq!(bytes.len(), len);
}

#[test]
fn download_cover_non_2xx_is_http_error() {
    let (base, _rx) = serve(|| tiny_http::Response::from_data(b"boom".to_vec()).with_status_code(500));

    match client(&base, "").download_cover("/assets/covers/1.png") {
        Err(Error::Http { status, .. }) => assert_eq!(status, 500),
        Err(other) => panic!("expected Http error, got {other:?}"),
        Ok(_) => panic!("expected error on 500"),
    }
}

fn cover_request_line(cover: &str) -> String {
    let (base, rx) = serve(|| tiny_http::Response::from_data(b"IMG".to_vec()));
    let bytes = client(&base, "tok").download_cover(cover).unwrap();
    assert_eq!(bytes, b"IMG");
    rx.recv().unwrap().path
}

#[test]
fn cover_timestamp_with_space_is_encoded() {
    let got = cover_request_line("/assets/romm/resources/roms/1/2/cover/small.png?ts=2025-06-01 12:34:56.123456");
    assert_eq!(
        got,
        "/assets/romm/resources/roms/1/2/cover/small.png?ts=2025-06-01%2012:34:56.123456"
    );
}

#[test]
fn cover_path_with_space_and_non_ascii_is_encoded() {
    let got = cover_request_line("/assets/roms/Asterix & Obélix/cover/small.png?ts=1");
    assert_eq!(got, "/assets/roms/Asterix%20&%20Ob%C3%A9lix/cover/small.png?ts=1");
}

#[test]
fn cover_already_encoded_path_is_not_double_encoded() {
    let got = cover_request_line("/assets/a%20b/c%C3%A9.png?ts=1%202");
    assert_eq!(got, "/assets/a%20b/c%C3%A9.png?ts=1%202");
}

#[test]
fn external_cover_url_is_encoded_without_token() {
    let (base, rx) = serve(|| tiny_http::Response::from_data(b"EXT".to_vec()));
    let bytes = client("http://127.0.0.1:1", "tok")
        .download_cover(&format!("{base}/img/a b.jpg"))
        .unwrap();
    assert_eq!(bytes, b"EXT");
    let seen = rx.recv().unwrap();
    assert_eq!(seen.path, "/img/a%20b.jpg");
    assert_eq!(seen.auth, None);
}

#[test]
fn ranged_request_sends_range_and_if_range_and_reports_206() {
    use romhop_core::ResumePoint;
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen2 = seen.clone();
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    thread::spawn(move || {
        for i in 0..3 {
            let req = server.recv().unwrap();
            let h = |n: &str| {
                req.headers()
                    .iter()
                    .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(n))
                    .map(|h| h.value.as_str().to_string())
            };
            seen2.lock().unwrap().push((h("Range"), h("If-Range")));
            let hdr = |k: &str, v: &str| tiny_http::Header::from_bytes(k, v).unwrap();
            let resp = match i {
                0 => tiny_http::Response::from_data(b"cdef".to_vec())
                    .with_status_code(206)
                    .with_header(hdr("Content-Range", "bytes 2-5/6"))
                    .with_header(hdr("ETag", "\"v2\"")),
                // Server ignores the range (e.g. stale validator): full body with a new Last-Modified.
                1 => tiny_http::Response::from_data(b"abcdef".to_vec())
                    .with_header(hdr("Last-Modified", "Wed, 01 Jan 2025 00:00:00 GMT")),
                // 206 that starts elsewhere than asked: refuse.
                _ => tiny_http::Response::from_data(b"ef".to_vec())
                    .with_status_code(206)
                    .with_header(hdr("Content-Range", "bytes 4-5/6")),
            };
            req.respond(resp).unwrap();
        }
    });
    let c = client(&base, "");
    let point = ResumePoint {
        offset: 2,
        validator: "\"v1\"".into(),
    };

    let mut got = c.stream_rom_content_from(1, "x", Some(&point)).unwrap();
    assert!(got.resumed);
    assert_eq!((got.full_size, got.stream.total), (Some(6), Some(4)));
    assert_eq!(got.validator.as_deref(), Some("\"v2\""));
    let mut body = Vec::new();
    got.stream.reader.read_to_end(&mut body).unwrap();
    assert_eq!(body, b"cdef");

    let got = c.stream_rom_content_from(1, "x", Some(&point)).unwrap();
    assert!(!got.resumed, "200 = restart from zero");
    assert_eq!(got.full_size, Some(6));
    assert_eq!(got.validator.as_deref(), Some("Wed, 01 Jan 2025 00:00:00 GMT"));

    assert!(matches!(
        c.stream_rom_content_from(1, "x", Some(&point)),
        Err(Error::Network(_))
    ));
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0], (Some("bytes=2-".into()), Some("\"v1\"".into())));
}
