//! What the frontend relies on: paths, headers, status codes, JSON and live updates.

use std::{fs, path::PathBuf, time::Duration};

use axum::{
    Router,
    body::{Body, BodyDataStream, to_bytes},
    http::{Request, Response, StatusCode},
};
use blindtest::{api, host_auth::HostAuth, service::RoomService};
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;

const HOST: &str = "X-Host-Token";
const PLAYER: &str = "X-Player-Token";

struct Server {
    app: Router,
    shutdown: CancellationToken,
}

impl Server {
    fn new() -> Self {
        Self::with_site(PathBuf::from("no-such-folder"))
    }

    fn with_site(dir: PathBuf) -> Self {
        let shutdown = CancellationToken::new();
        let rooms = RoomService::new(HostAuth::new("secret".into()));
        let origins = vec!["http://localhost:4000".parse().unwrap()];
        let app = api::app(rooms, origins, dir, shutdown.clone());
        Self { app, shutdown }
    }

    async fn send(&self, request: Request<Body>) -> Response<Body> {
        self.app.clone().oneshot(request).await.unwrap()
    }

    /// Sends a request and reads the JSON answer.
    async fn call(
        &self,
        method: &str,
        path: &str,
        header: Option<(&str, &str)>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path);
        if let Some((name, value)) = header {
            request = request.header(name, value);
        }
        let body = match body {
            Some(json) => {
                request = request.header("Content-Type", "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        let response = self.send(request.body(body).unwrap()).await;
        let status = response.status();
        (status, serde_json::from_str(&text(response).await).unwrap())
    }

    /// Logs in and creates a room. Returns the host token and the path of the room.
    async fn create_room(&self) -> (String, String) {
        let password = json!({ "password": "secret" });
        let (status, login) = self
            .call("POST", "/api/host/login", None, Some(password))
            .await;
        assert_eq!(status, StatusCode::OK);
        let token = login["token"].as_str().unwrap().to_owned();
        let (status, room) = self
            .call("POST", "/api/rooms", Some((HOST, &token)), None)
            .await;
        assert_eq!(status, StatusCode::OK);
        let path = format!("/api/rooms/{}", room["code"].as_str().unwrap());
        (token, path)
    }
}

fn get(path: &str) -> Request<Body> {
    Request::get(path).body(Body::empty()).unwrap()
}

async fn text(response: Response<Body>) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// The room sent in the next live update.
async fn next_update(stream: &mut BodyDataStream) -> Value {
    let chunk = timeout(Duration::from_secs(5), stream.next())
        .await
        .expect("an update arrives")
        .expect("the stream is open")
        .unwrap();
    let event = std::str::from_utf8(&chunk).unwrap();
    let data = event
        .strip_prefix("event: room\ndata: ")
        .expect("a room event");
    serde_json::from_str(data.trim_end()).unwrap()
}

#[tokio::test]
async fn a_whole_song() {
    let server = Server::new();
    let (host, room) = server.create_room().await;
    let host = Some((HOST, host.as_str()));

    let name = Some(json!({ "name": " Alice " }));
    let (status, alice) = server
        .call("POST", &format!("{room}/players"), None, name)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(alice["name"], "Alice");
    let id = alice["playerId"].as_str().unwrap();
    let player = Some((PLAYER, alice["token"].as_str().unwrap()));

    let (status, me) = server
        .call("GET", &format!("{room}/me"), player, None)
        .await;
    assert_eq!((status, &me), (StatusCode::OK, &alice));

    server
        .call("POST", &format!("{room}/round/next"), host, None)
        .await;
    let (status, view) = server
        .call("POST", &format!("{room}/buzz"), player, None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let at = view["buzzes"][0]["at"].as_str().unwrap();
    assert!(at.ends_with('Z'), "JavaScript can parse {at}");
    assert_eq!(
        view,
        json!({
            "code": view["code"],
            "state": "LOCKED",
            "songNumber": 1,
            "version": 3,
            "players": [{ "id": id, "name": "Alice", "score": 0, "lockedOut": false }],
            "buzzes": [{ "playerId": id, "name": "Alice", "at": at, "result": "PENDING" }],
        })
    );

    let (_, view) = server
        .call("POST", &format!("{room}/round/correct"), host, None)
        .await;
    assert_eq!(view["state"], "REVEALED");
    assert_eq!(view["players"][0]["score"], 1);

    let delta = Some(json!({ "delta": -2 }));
    let (_, view) = server
        .call("POST", &format!("{room}/players/{id}/score"), host, delta)
        .await;
    assert_eq!(view["players"][0]["score"], -1);

    let (status, view) = server
        .call("DELETE", &format!("{room}/players/{id}"), host, None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["players"], json!([]));

    let (status, _) = server
        .call("GET", &format!("{room}/me"), player, None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND); // sends the guest back to the join page
}

#[tokio::test]
async fn errors_have_a_status_and_a_message() {
    let server = Server::new();
    let (host, room) = server.create_room().await;
    let host = Some((HOST, host.as_str()));
    let players = format!("{room}/players");
    let wrong_password = Some(json!({ "password": "nope" }));
    let cases = [
        (
            server
                .call("POST", "/api/host/login", None, wrong_password)
                .await,
            403,
            "Wrong password",
        ),
        (
            server.call("POST", "/api/rooms", None, None).await,
            403,
            "Please log in as host again",
        ),
        (
            server
                .call("POST", &format!("{room}/buzz"), None, None)
                .await,
            403,
            "Not allowed",
        ),
        (
            server.call("GET", "/api/rooms/NOPE", None, None).await,
            404,
            "Room NOPE doesn't exist",
        ),
        (
            server
                .call("GET", "/api/rooms/NOPE/events", None, None)
                .await,
            404,
            "Room NOPE doesn't exist",
        ),
        (
            server
                .call("POST", &format!("{room}/round/wrong"), host, None)
                .await,
            409,
            "Nobody has buzzed",
        ),
        (
            server.call("POST", &players, None, Some(json!({}))).await,
            400,
            "Bad Request",
        ),
        (
            server.call("POST", &players, None, None).await,
            415,
            "Unsupported Media Type",
        ),
        (
            server.call("PUT", &room, None, None).await,
            405,
            "Method Not Allowed",
        ),
        (
            server.call("GET", "/api/nope", None, None).await,
            404,
            "Not Found",
        ),
    ];
    for ((status, body), expected_status, message) in cases {
        assert_eq!(body, json!({ "error": message }));
        assert_eq!(status.as_u16(), expected_status, "{message}");
    }
}

#[tokio::test]
async fn live_updates_start_with_the_room_and_end_on_shutdown() {
    let server = Server::new();
    let (host, room) = server.create_room().await;
    let response = server.send(get(&format!("{room}/events"))).await;
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let mut stream = response.into_body().into_data_stream();
    assert_eq!(next_update(&mut stream).await["state"], "WAITING");

    let next = format!("{room}/round/next");
    server.call("POST", &next, Some((HOST, &host)), None).await;
    assert_eq!(next_update(&mut stream).await["state"], "OPEN");

    server.shutdown.cancel();
    let end = timeout(Duration::from_secs(5), stream.next()).await;
    assert!(end.expect("the stream ends").is_none());
}

#[tokio::test]
async fn only_the_development_frontend_may_call_from_another_origin() {
    let server = Server::new();
    for (origin, allowed) in [
        ("http://localhost:4000", true),
        ("https://evil.example", false),
    ] {
        let preflight = Request::options("/api/rooms")
            .header("Origin", origin)
            .header("Access-Control-Request-Method", "POST")
            .header("Access-Control-Request-Headers", "x-host-token")
            .body(Body::empty())
            .unwrap();
        let response = server.send(preflight).await;
        let header = response.headers().get("access-control-allow-origin");
        assert_eq!(header.is_some_and(|value| value == origin), allowed);
    }
}

#[tokio::test]
async fn serves_the_exported_site() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("site");
    let site = root.join("out");
    fs::create_dir_all(site.join("_next")).unwrap();
    fs::write(root.join("secret.txt"), "secret").unwrap();
    for (file, content) in [
        ("index.html", "home"),
        ("host.html", "host"),
        ("404.html", "lost"),
        ("_next/app.js", "js"),
    ] {
        fs::write(site.join(file), content).unwrap();
    }
    let server = Server::with_site(site);

    for (path, status, content) in [
        ("/", 200, "home"),
        ("/?code=XMAS", 200, "home"),
        ("/host", 200, "host"),
        ("/host/", 200, "host"),
        ("/host.html", 200, "host"),
        ("/_next/app.js", 200, "js"),
        ("/_next", 404, "lost"),
        ("/nope", 404, "lost"),
        ("/../secret.txt", 404, "lost"),
        ("/%2e%2e/secret.txt", 404, "lost"),
        ("/..%5csecret.txt", 404, "lost"),
    ] {
        let response = server.send(get(path)).await;
        assert_eq!(response.status().as_u16(), status, "{path}");
        assert_eq!(text(response).await, content, "{path}");
    }
    let response = server.send(get("/host")).await;
    assert_eq!(response.headers()["content-type"], "text/html");
}
