use std::sync::{Arc, Mutex};

use romhop_core::error::Error;
use romhop_core::model::Rom;
use romhop_core::romm_client::RommClient;

/// One request as the fake server saw it.
#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    query: String,
    auth: Option<String>,
}

impl Seen {
    fn param(&self, key: &str) -> Option<String> {
        self.query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_string())
    }
}

struct Fake {
    base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

/// In-process HTTP server on a free local port. `respond` maps each request to (status, body).
fn fake(respond: impl Fn(&Seen) -> (u16, String) + Send + 'static) -> Fake {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            let (path, query) = match url.split_once('?') {
                Some((p, q)) => (p.to_string(), q.to_string()),
                None => (url, String::new()),
            };
            let auth = req
                .headers()
                .iter()
                .find(|h| h.field.equiv("Authorization"))
                .map(|h| h.value.as_str().to_string());
            let rec = Seen {
                method: req.method().to_string(),
                path,
                query,
                auth,
            };
            let (status, body) = respond(&rec);
            log.lock().unwrap().push(rec);
            let _ = req.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    Fake {
        base: format!("http://127.0.0.1:{port}"),
        seen,
    }
}

fn client(f: &Fake) -> RommClient {
    RommClient::new(&f.base, "rmm_test")
}

fn offset_of(s: &Seen) -> u64 {
    s.param("offset").unwrap().parse().unwrap()
}

#[test]
fn ping_hits_roms_with_limit_one_and_bearer_token() {
    let f = fake(|_| (200, r#"{"items":[],"total":0}"#.into()));
    client(&f).ping().unwrap();
    let seen = f.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "GET");
    assert_eq!(seen[0].path, "/api/roms");
    assert_eq!(seen[0].param("limit").as_deref(), Some("1"));
    assert_eq!(seen[0].param("offset").as_deref(), Some("0"));
    assert_eq!(seen[0].auth.as_deref(), Some("Bearer rmm_test"));
}

#[test]
fn ping_http_error_is_err() {
    let f = fake(|_| (401, r#"{"detail":"bad token"}"#.into()));
    let err = client(&f).ping().unwrap_err();
    assert!(matches!(err, Error::Http { status: 401, .. }), "got {err:?}");
}

#[test]
fn empty_token_sends_no_auth_and_trailing_slash_is_trimmed() {
    let f = fake(|_| (200, "[]".into()));
    let c = RommClient::new(&format!("{}/", f.base), "");
    c.ping().unwrap();
    let seen = f.seen.lock().unwrap();
    assert_eq!(seen[0].path, "/api/roms");
    assert_eq!(seen[0].auth, None);
}

#[test]
fn list_roms_parses_all_fields() {
    let f = fake(|_| {
        (
            200,
            r#"{"items":[{
            "id":18,"name":"Metal Gear Solid (USA)","platform_slug":"psx",
            "platform_name":"Sony PlayStation",
            "fs_name":"Metal Gear Solid (USA).cue","fs_name_no_ext":"Metal Gear Solid (USA)",
            "has_multiple_files":true,
            "files":[{"id":1,"file_name":"Metal Gear Solid (USA).cue"},{"id":2,"file_name":"track01.bin"}],
            "url_cover":"/assets/covers/18.png",
            "regions":["USA"],"languages":["en"],"tags":["Official"],
            "revision":"1","merged_screenshots":["/s/18.png"]
        }],"total":1,"limit":100,"offset":0}"#
                .into(),
        )
    });
    let roms = client(&f).list_roms(None).unwrap();
    assert_eq!(
        roms,
        vec![Rom {
            id: 18,
            name: "Metal Gear Solid (USA)".into(),
            platform_slug: "psx".into(),
            fs_name: "Metal Gear Solid (USA).cue".into(),
            fs_name_no_ext: "Metal Gear Solid (USA)".into(),
            file_names: vec!["Metal Gear Solid (USA).cue".into(), "track01.bin".into()],
            has_multiple_files: true,
            url_cover: Some("/assets/covers/18.png".into()),
            platform_name: Some("Sony PlayStation".into()),
            regions: vec!["USA".into()],
            languages: vec!["en".into()],
            tags: vec!["Official".into()],
            revision: Some("1".into()),
            screenshots: vec!["/s/18.png".into()],
            ..Default::default()
        }]
    );
}

#[test]
fn list_roms_tolerates_null_and_missing_optional_fields() {
    let f = fake(|_| {
        (
            200,
            r#"{"items":[{
            "id":1,"name":"X","platform_slug":"psx",
            "fs_name":"X.cue","fs_name_no_ext":"X",
            "files":null,"has_multiple_files":null,"regions":null
        }],"total":1}"#
                .into(),
        )
    });
    let roms = client(&f).list_roms(None).unwrap();
    assert!(roms[0].file_names.is_empty());
    assert!(!roms[0].has_multiple_files);
    assert!(roms[0].regions.is_empty());
    assert_eq!(roms[0].url_cover, None);
}

#[test]
fn list_roms_pages_until_total_reached() {
    // 250 roms served 100 per page: expect requests at offset 0, 100, 200 and no more.
    let f = fake(|s| {
        let offset: u64 = s.param("offset").unwrap().parse().unwrap();
        let count = (250 - offset).min(100);
        let items: Vec<_> = (offset..offset + count)
            .map(|id| {
                serde_json::json!({
                    "id": id, "name": format!("R{id}"), "platform_slug": "psx",
                    "fs_name": "f", "fs_name_no_ext": "f",
                })
            })
            .collect();
        (200, serde_json::json!({"items": items, "total": 250}).to_string())
    });
    let roms = client(&f).list_roms(None).unwrap();
    let ids: Vec<i64> = roms.iter().map(|r| r.id).collect();
    assert_eq!(ids, (0..250).collect::<Vec<i64>>());

    let seen = f.seen.lock().unwrap();
    let offsets: Vec<u64> = seen.iter().map(offset_of).collect();
    assert_eq!(offsets, vec![0, 100, 200]);
    // The server here caps pages at 100: paging advances by what came back, not by what was asked.
    assert!(seen.iter().all(|s| s.param("limit").as_deref() == Some("1000")));
}

#[test]
fn list_roms_stops_on_empty_page_even_if_total_is_higher() {
    let f = fake(|_| (200, r#"{"items":[],"total":500}"#.into()));
    let roms = client(&f).list_roms(None).unwrap();
    assert!(roms.is_empty());
    assert_eq!(f.seen.lock().unwrap().len(), 1);
}

#[test]
fn list_roms_accepts_bare_list_as_single_page() {
    let f = fake(|_| {
        (
            200,
            r#"[{"id":3,"name":"Sonic","platform_slug":"genesis","fs_name":"Sonic.md","fs_name_no_ext":"Sonic"}]"#
                .into(),
        )
    });
    let roms = client(&f).list_roms(None).unwrap();
    assert_eq!(roms.len(), 1);
    assert_eq!(roms[0].id, 3);
    assert_eq!(f.seen.lock().unwrap().len(), 1);
}

#[test]
fn list_roms_sends_search_term_only_when_given() {
    let f = fake(|_| (200, r#"{"items":[],"total":0}"#.into()));
    let c = client(&f);
    c.list_roms(Some("Sonic")).unwrap();
    c.list_roms(None).unwrap();
    let seen = f.seen.lock().unwrap();
    assert_eq!(seen[0].param("search_term").as_deref(), Some("Sonic"));
    assert_eq!(seen[1].param("search_term"), None);
}

#[test]
fn list_roms_http_error_is_err() {
    let f = fake(|_| (500, String::new()));
    let err = client(&f).list_roms(None).unwrap_err();
    assert!(matches!(err, Error::Http { status: 500, .. }), "got {err:?}");
}

#[test]
fn list_platforms_returns_array_with_bearer() {
    let f = fake(|_| (200, r#"[{"id":1,"fs_slug":"genesis"}]"#.into()));
    let platforms = client(&f).list_platforms().unwrap();
    assert_eq!(platforms.len(), 1);
    assert_eq!(platforms[0]["fs_slug"], "genesis");
    let seen = f.seen.lock().unwrap();
    assert_eq!(seen[0].path, "/api/platforms");
    assert_eq!(seen[0].auth.as_deref(), Some("Bearer rmm_test"));
}

#[test]
fn list_platforms_403_is_http_error() {
    let f = fake(|_| (403, r#"{"detail":"Forbidden"}"#.into()));
    let err = client(&f).list_platforms().unwrap_err();
    assert!(matches!(err, Error::Http { status: 403, .. }), "got {err:?}");
}
