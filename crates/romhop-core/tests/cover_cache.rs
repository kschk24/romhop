use std::thread;

use romhop_core::Error;
use romhop_core::cover_cache::cover_bytes;
use romhop_core::model::Rom;
use romhop_core::romm_client::RommClient;

fn rom() -> Rom {
    Rom {
        id: 3,
        url_cover: Some("/cover.png".into()),
        ..Rom::default()
    }
}

#[test]
fn empty_cached_file_is_refetched_then_served_without_connecting() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr());
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let _ = req.respond(tiny_http::Response::from_data(b"IMG".to_vec()));
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let cached = dir.path().join("covers/3.img");
    std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
    std::fs::write(&cached, b"").unwrap();

    let got = cover_bytes(dir.path(), &rom(), || Ok::<_, Error>(RommClient::new(&base, "")));
    assert_eq!(got.unwrap().unwrap(), b"IMG");
    assert_eq!(std::fs::read(&cached).unwrap(), b"IMG");

    let got = cover_bytes(dir.path(), &rom(), || Err(Error::Config("no connect".into())));
    assert_eq!(got.unwrap().unwrap(), b"IMG");
}
