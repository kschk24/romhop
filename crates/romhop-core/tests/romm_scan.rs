use std::collections::BTreeSet;
use std::net::TcpListener;
use std::time::Duration;

use romhop_core::Error;
use romhop_core::romm_client::RommClient;
use tiny_http::{Response, Server};
use tungstenite::Message;

/// One-shot fake Socket.IO server. `reply` is the event frame sent after the scan emit (None = stay silent).
/// Returns the base url and a handle yielding (Authorization header, emit frame).
fn fake_sio(reply: Option<&'static str>) -> (String, std::thread::JoinHandle<(String, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut auth = String::new();
        let mut ws = tungstenite::accept_hdr(stream, |req: &tungstenite::handshake::server::Request, resp| {
            assert!(req.uri().to_string().starts_with("/ws/socket.io/"));
            auth = req
                .headers()
                .get("Authorization")
                .unwrap()
                .to_str()
                .unwrap()
                .to_string();
            Ok(resp)
        })
        .unwrap();
        ws.send(Message::text(
            r#"0{"sid":"x","pingInterval":25000,"pingTimeout":20000}"#,
        ))
        .unwrap();
        assert_eq!(ws.read().unwrap().into_text().unwrap().as_str(), "40");
        ws.send(Message::text(r#"40{"sid":"y"}"#)).unwrap();
        // a ping must be answered before the emit arrives
        ws.send(Message::text("2")).unwrap();
        let emit = loop {
            let t = ws.read().unwrap().into_text().unwrap().to_string();
            if t == "3" {
                continue;
            }
            break t;
        };
        if let Some(r) = reply {
            ws.send(Message::text(r)).unwrap();
        }
        // wait for the client to disconnect
        while let Ok(m) = ws.read() {
            if m.is_close() {
                break;
            }
        }
        (auth, emit)
    });
    (url, h)
}

#[test]
fn trigger_scan_success_sends_quick_scan_with_auth() {
    let (url, h) = fake_sio(Some(r#"42["scan:done",{"new_roms":3}]"#));
    let v = RommClient::new(&url, "tok")
        .trigger_scan(7, Duration::from_secs(5))
        .unwrap();
    assert_eq!(v, serde_json::json!({"new_roms": 3}));
    let (auth, emit) = h.join().unwrap();
    assert_eq!(auth, "Bearer tok");
    assert_eq!(
        emit,
        r#"42["scan",{"apis":[],"platforms":[7],"roms_ids":[],"type":"quick"}]"#
    );
}

#[test]
fn trigger_scan_failures() {
    // unreachable socket
    let dead = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", dead.local_addr().unwrap());
    drop(dead);
    let e = RommClient::new(&url, "t")
        .trigger_scan(7, Duration::from_secs(1))
        .unwrap_err();
    assert!(matches!(e, Error::ScanConnect(_)), "{e:?}");
    // done_ko
    let (url, h) = fake_sio(Some(r#"42["scan:done_ko",{"err":"boom"}]"#));
    let e = RommClient::new(&url, "t")
        .trigger_scan(7, Duration::from_secs(5))
        .unwrap_err();
    assert!(
        matches!(&e, Error::Scan(m) if m.starts_with("scan:done_ko: ") && m.contains("boom")),
        "{e:?}"
    );
    h.join().unwrap();
    // silence -> timeout
    let (url, h) = fake_sio(None);
    let e = RommClient::new(&url, "t")
        .trigger_scan(7, Duration::from_millis(100))
        .unwrap_err();
    assert!(
        matches!(&e, Error::Scan(m) if m == "Scan timed out after 0.1s"),
        "{e:?}"
    );
    h.join().unwrap();
}

#[test]
fn find_roms_by_fs_names_filters_platform_and_name() {
    let server = Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let body = r#"{"items":[
              {"id":1,"name":"Sonic","platform_slug":"genesis","fs_name":"Sonic.md","fs_name_no_ext":"Sonic","files":[]},
              {"id":2,"name":"Mario","platform_slug":"snes","fs_name":"Sonic.md","fs_name_no_ext":"Sonic","files":[]},
              {"id":3,"name":"Knux","platform_slug":"genesis","fs_name":"Knux.md","fs_name_no_ext":"Knux","files":[]}],"total":3}"#;
            let _ = req.respond(Response::from_string(body));
        }
    });
    let c = RommClient::new(&url, "t");
    let names = BTreeSet::from(["Sonic.md".to_string()]);
    let roms = c.find_roms_by_fs_names("genesis", &names, None).unwrap();
    assert_eq!(roms.iter().map(|r| r.id).collect::<Vec<_>>(), vec![1]);
    assert!(c.find_roms_by_fs_names("n64", &names, None).unwrap().is_empty());
}

#[test]
fn trigger_scan_times_out_when_the_upgrade_is_never_answered() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let held = listener.accept().unwrap();
        std::thread::sleep(Duration::from_secs(3));
        drop(held);
    });
    let started = std::time::Instant::now();
    let err = RommClient::new(&url, "tok")
        .trigger_scan(1, Duration::from_millis(300))
        .unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    assert!(matches!(err, Error::ScanConnect(_)), "{err:?}");
}
