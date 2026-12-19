use std::{
    convert::Infallible,
    path::{self, PathBuf},
    sync::Arc,
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{FromRequest, FromRequestParts, Path, Request, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, request::Parts},
    response::{
        IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{delete, get, post},
};
use futures_util::{Stream, StreamExt};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio_stream::wrappers::WatchStream;
use tokio_util::sync::CancellationToken;
use tower_http::cors::{Any, CorsLayer};

use crate::{
    error::GameError,
    room::{Player, Room, RoomView},
    service::RoomService,
    site,
};

const HEARTBEAT: Duration = Duration::from_secs(15);

#[derive(Clone)]
struct AppState {
    rooms: Arc<RoomService>,
    shutdown: CancellationToken,
}

/// The whole site: the API under /api and the frontend everywhere else.
/// Cancelling `shutdown` ends the live streams, which would otherwise keep the server running.
pub fn app(
    rooms: RoomService,
    cors_origins: Vec<HeaderValue>,
    static_dir: PathBuf,
    shutdown: CancellationToken,
) -> Router {
    // Only needed in development, where the frontend runs on its own port
    let cors = CorsLayer::new()
        .allow_origin(cors_origins)
        .allow_methods(Any)
        .allow_headers(Any);

    let api = Router::new()
        .route("/health", get(health))
        .route("/host/login", post(login))
        .route("/rooms", post(create_room))
        .route("/rooms/{code}", get(view))
        .route("/rooms/{code}/host", get(host_view))
        .route("/rooms/{code}/round/next", post(next_song))
        .route("/rooms/{code}/round/correct", post(correct))
        .route("/rooms/{code}/round/wrong", post(wrong))
        .route("/rooms/{code}/round/skip", post(skip))
        .route("/rooms/{code}/players", post(join))
        .route("/rooms/{code}/players/{player_id}", delete(remove_player))
        .route("/rooms/{code}/players/{player_id}/score", post(score))
        .route("/rooms/{code}/me", get(me))
        .route("/rooms/{code}/buzz", post(buzz))
        .route("/rooms/{code}/events", get(events))
        .fallback(async || error_response(StatusCode::NOT_FOUND, "Not Found"))
        .method_not_allowed_fallback(async || {
            error_response(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed")
        })
        .layer(cors)
        .with_state(AppState {
            rooms: Arc::new(rooms),
            shutdown,
        });

    let static_dir: Arc<path::Path> = static_dir.into();
    Router::new().nest("/api", api).fallback(
        move |method: Method, uri: Uri, headers: HeaderMap| async move {
            site::serve(&static_dir, &method, &uri, &headers).await
        },
    )
}

/// Every error has this shape; the frontend shows the message to the player.
pub fn error_response(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

impl IntoResponse for GameError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::NotFound(message) => (StatusCode::NOT_FOUND, message),
            Self::Forbidden(message) => (StatusCode::FORBIDDEN, message),
            Self::RuleViolation(message) => (StatusCode::CONFLICT, message),
        };
        error_response(status, &message)
    }
}

// ---- request parts ----

/// The X-Host-Token header, if any. `RoomService` checks it.
struct HostToken(Option<String>);

impl<S: Sync> FromRequestParts<S> for HostToken {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(header(parts, "x-host-token")))
    }
}

/// The X-Player-Token header, which guest calls must have.
struct PlayerToken(String);

impl<S: Sync> FromRequestParts<S> for PlayerToken {
    type Rejection = GameError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        header(parts, "x-player-token")
            .map(Self)
            .ok_or_else(|| GameError::forbidden("Not allowed"))
    }
}

fn header(parts: &Parts, name: &str) -> Option<String> {
    Some(parts.headers.get(name)?.to_str().ok()?.to_owned())
}

/// Like axum's `Json`, but a bad request gets a JSON error instead of plain text.
struct Body<T>(T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::from_request(request, state).await {
            Ok(Json(body)) => Ok(Self(body)),
            Err(rejection) => {
                let status = match &rejection {
                    JsonRejection::JsonDataError(_) => StatusCode::BAD_REQUEST,
                    other => other.status(),
                };
                let message = status.canonical_reason().unwrap_or("Bad Request");
                Err(error_response(status, message))
            }
        }
    }
}

#[derive(Deserialize)]
struct LoginRequest {
    password: String,
}

#[derive(Deserialize)]
struct JoinRequest {
    name: String,
}

#[derive(Deserialize)]
struct ScoreRequest {
    delta: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JoinResponse {
    player_id: String,
    token: String,
    name: String,
}

impl From<Player> for JoinResponse {
    fn from(player: Player) -> Self {
        Self {
            player_id: player.id,
            token: player.token,
            name: player.name,
        }
    }
}

type ApiResult<T> = Result<Json<T>, GameError>;

/// Lets the hosting platform check the app is up.
async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

// ---- host ----

async fn login(State(app): State<AppState>, Body(body): Body<LoginRequest>) -> ApiResult<Value> {
    let token = app.rooms.login(&body.password).await?;
    Ok(Json(json!({ "token": token })))
}

async fn create_room(State(app): State<AppState>, host: HostToken) -> ApiResult<RoomView> {
    app.rooms.create_room(host.0.as_deref()).map(Json)
}

async fn host_view(
    State(app): State<AppState>,
    Path(code): Path<String>,
    host: HostToken,
) -> ApiResult<RoomView> {
    app.rooms.host_view(&code, host.0.as_deref()).map(Json)
}

async fn next_song(
    State(app): State<AppState>,
    Path(code): Path<String>,
    host: HostToken,
) -> ApiResult<RoomView> {
    host_action(&app, &code, &host, Room::next_song)
}

async fn correct(
    State(app): State<AppState>,
    Path(code): Path<String>,
    host: HostToken,
) -> ApiResult<RoomView> {
    host_action(&app, &code, &host, Room::mark_correct)
}

async fn wrong(
    State(app): State<AppState>,
    Path(code): Path<String>,
    host: HostToken,
) -> ApiResult<RoomView> {
    host_action(&app, &code, &host, Room::mark_wrong)
}

async fn skip(
    State(app): State<AppState>,
    Path(code): Path<String>,
    host: HostToken,
) -> ApiResult<RoomView> {
    host_action(&app, &code, &host, Room::skip_song)
}

async fn score(
    State(app): State<AppState>,
    Path((code, player_id)): Path<(String, String)>,
    host: HostToken,
    Body(body): Body<ScoreRequest>,
) -> ApiResult<RoomView> {
    host_action(&app, &code, &host, |room| {
        room.adjust_score(&player_id, body.delta)
    })
}

async fn remove_player(
    State(app): State<AppState>,
    Path((code, player_id)): Path<(String, String)>,
    host: HostToken,
) -> ApiResult<RoomView> {
    host_action(&app, &code, &host, |room| room.remove_player(&player_id))
}

fn host_action(
    app: &AppState,
    code: &str,
    host: &HostToken,
    action: impl FnOnce(&mut Room) -> Result<(), GameError>,
) -> ApiResult<RoomView> {
    app.rooms
        .host_action(code, host.0.as_deref(), action)
        .map(Json)
}

// ---- guests ----

async fn view(State(app): State<AppState>, Path(code): Path<String>) -> ApiResult<RoomView> {
    app.rooms.view(&code).map(Json)
}

async fn join(
    State(app): State<AppState>,
    Path(code): Path<String>,
    Body(body): Body<JoinRequest>,
) -> ApiResult<JoinResponse> {
    Ok(Json(app.rooms.join(&code, &body.name)?.into()))
}

async fn me(
    State(app): State<AppState>,
    Path(code): Path<String>,
    player: PlayerToken,
) -> ApiResult<JoinResponse> {
    Ok(Json(app.rooms.me(&code, &player.0)?.into()))
}

async fn buzz(
    State(app): State<AppState>,
    Path(code): Path<String>,
    player: PlayerToken,
) -> ApiResult<RoomView> {
    app.rooms.buzz(&code, &player.0).map(Json)
}

/// Live updates: sends the room right away, then again after every change.
async fn events(
    State(app): State<AppState>,
    Path(code): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, axum::Error>>>, GameError> {
    let updates = WatchStream::new(app.rooms.subscribe(&code)?)
        .map(|view| Event::default().event("room").json_data(view))
        .take_until(app.shutdown.cancelled_owned());
    // A comment every few seconds stops proxies from closing streams that look idle
    let heartbeat = KeepAlive::new().interval(HEARTBEAT).text("ping");
    Ok(Sse::new(updates).keep_alive(heartbeat))
}
