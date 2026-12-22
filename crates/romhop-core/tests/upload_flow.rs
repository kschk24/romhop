//! Upload orchestration: plan buckets, platform auto-create, session path.
use std::sync::{Arc, Mutex};

use romhop_core::local_index::LocalGame;
use romhop_core::model::Overrides;
use romhop_core::romm_client::RommClient;
use romhop_core::upload_flow::{PlatformEvent, UploadPlan, resolve_jobs};
use romhop_core::upload_session::UploadSession;
use serde_json::json;

fn game(system: &str, name: &str) -> LocalGame {
    LocalGame {
        system: system.into(),
        game_name: name.into(),
        file_names: vec![format!("{name}.rom")],
        match_key: name.to_lowercase(),
    }
}

/// GET /api/platforms -> snes only. POST /api/platforms: slug `nes` -> 500, anything else created as id 9.
/// Returns (url, POST bodies seen).
fn serve() -> (String, Arc<Mutex<Vec<String>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    let posts = Arc::new(Mutex::new(Vec::new()));
    let p = posts.clone();
    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            if req.method() == &tiny_http::Method::Post {
                let mut body = String::new();
                std::io::Read::read_to_string(req.as_reader(), &mut body).unwrap();
                p.lock().unwrap().push(body.clone());
                let _ = if body.contains("\"nes\"") {
                    req.respond(tiny_http::Response::empty(500))
                } else {
                    req.respond(tiny_http::Response::from_string(
                        json!({"id": 9, "slug": "gba"}).to_string(),
                    ))
                };
            } else {
                let body = json!([{"id": 7, "slug": "snes", "fs_slug": "snes", "name": "Super Nintendo"}]);
                let _ = req.respond(tiny_http::Response::from_string(body.to_string()));
            }
        }
    });
    (url, posts)
}

#[test]
fn plan_orders_existing_before_missing() {
    let platforms = vec![json!({"id": 7, "slug": "snes", "fs_slug": "snes", "name": "Super Nintendo"})];
    let games = [game("gba", "A"), game("snes", "B")];
    let plan = UploadPlan::new(&games, &platforms, &Overrides::new());
    let order: Vec<_> = plan
        .targets
        .iter()
        .map(|t| (t.game.game_name.as_str(), t.platform_id))
        .collect();
    assert_eq!(order, [("B", Some(7)), ("A", None)]);
    assert_eq!(plan.targets[0].platform_name.as_deref(), Some("Super Nintendo"));
    assert!(plan.unresolvable.is_empty());
    assert_eq!(plan.existing_jobs().len(), 1);
    assert_eq!(plan.missing().len(), 1);
}

#[test]
fn missing_platform_is_created_and_failure_drops_only_that_game() {
    let (url, posts) = serve();
    let client = RommClient::new(&url, "tok");
    let platforms = client.list_platforms().unwrap();
    let games = [game("snes", "Have"), game("gba", "New"), game("nes", "Broken")];
    let plan = UploadPlan::new(&games, &platforms, &Overrides::new());

    let mut events = Vec::new();
    let jobs = resolve_jobs(&client, &plan.targets, &mut |e| {
        events.push(match e {
            PlatformEvent::Created { slug, id } => format!("created {slug} {id}"),
            PlatformEvent::Failed { slug, .. } => format!("failed {slug}"),
        });
    });
    let got: Vec<_> = jobs
        .iter()
        .map(|(g, id, slug)| (g.game_name.as_str(), *id, slug.as_str()))
        .collect();
    assert_eq!(got, [("Have", 7, "snes"), ("New", 9, "gba")]);
    assert_eq!(events, ["created gba 9", "failed nes"]);
    assert_eq!(posts.lock().unwrap().len(), 2, "existing platform needs no POST");
}

#[test]
fn session_file_sits_beside_the_mapping_cache() {
    let dir = tempfile::tempdir().unwrap();
    let s = UploadSession::beside(&dir.path().join("data/mapping_cache.json"));
    assert_eq!(s.path, dir.path().join("data/upload_session.json"));
}
