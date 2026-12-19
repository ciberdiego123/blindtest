use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use tokio::sync::watch;

use crate::{
    error::GameError,
    host_auth::HostAuth,
    lock,
    room::{Player, Room, RoomView},
};

const CODE_LENGTH: usize = 4;
const MAX_ROOMS: usize = 200;
// No I or O, so codes can't be confused with 1 and 0 when read aloud or typed
const CODE_LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";

/// A room plus the channel that pushes its newest state to every screen watching it.
struct LiveRoom {
    host_token: String,
    room: Mutex<Room>,
    updates: watch::Sender<RoomView>,
}

impl LiveRoom {
    fn view(&self) -> RoomView {
        self.updates.borrow().clone()
    }

    /// Applies one change and, if it was allowed, sends the new state to every screen.
    /// The lock is held throughout, so screens receive changes in order.
    fn change<T>(
        &self,
        action: impl FnOnce(&mut Room) -> Result<T, GameError>,
    ) -> Result<(T, RoomView), GameError> {
        let mut room = lock(&self.room);
        let result = action(&mut room)?;
        let version = self.updates.borrow().version + 1;
        let view = room.view(version);
        self.updates.send_replace(view.clone());
        Ok((result, view))
    }
}

/// Everything hosts and guests can do. Rooms live in memory and end with the server.
pub struct RoomService {
    host_auth: HostAuth,
    rooms: Mutex<HashMap<String, Arc<LiveRoom>>>,
}

impl RoomService {
    pub fn new(host_auth: HostAuth) -> Self {
        Self {
            host_auth,
            rooms: Mutex::default(),
        }
    }

    pub fn view(&self, code: &str) -> Result<RoomView, GameError> {
        Ok(self.room(code)?.view())
    }

    /// The room's current state, then its new state after every change.
    pub fn subscribe(&self, code: &str) -> Result<watch::Receiver<RoomView>, GameError> {
        Ok(self.room(code)?.updates.subscribe())
    }

    // ---- guests ----

    pub fn join(&self, code: &str, name: &str) -> Result<Player, GameError> {
        let (player, _) = self.room(code)?.change(|room| room.add_player(name))?;
        Ok(player)
    }

    pub fn me(&self, code: &str, player_token: &str) -> Result<Player, GameError> {
        let live = self.room(code)?;
        let room = lock(&live.room);
        room.player_by_token(player_token).cloned()
    }

    pub fn buzz(&self, code: &str, player_token: &str) -> Result<RoomView, GameError> {
        let (_, view) = self.room(code)?.change(|room| room.buzz(player_token))?;
        Ok(view)
    }

    // ---- host ----

    pub async fn login(&self, password: &str) -> Result<String, GameError> {
        self.host_auth.login(password).await
    }

    pub fn create_room(&self, host_token: Option<&str>) -> Result<RoomView, GameError> {
        let host_token = self.host_auth.require_host(host_token)?;
        let mut rooms = lock(&self.rooms);
        if rooms.len() >= MAX_ROOMS {
            return Err(GameError::rule("Too many rooms on this server"));
        }
        let code = loop {
            let code = random_code();
            if !rooms.contains_key(&code) {
                break code;
            }
        };
        let room = Room::new(code.clone());
        let view = room.view(0);
        let live = LiveRoom {
            host_token: host_token.to_owned(),
            room: Mutex::new(room),
            updates: watch::Sender::new(view.clone()),
        };
        rooms.insert(code, Arc::new(live));
        Ok(view)
    }

    pub fn host_view(&self, code: &str, host_token: Option<&str>) -> Result<RoomView, GameError> {
        Ok(self.host_room(code, host_token)?.view())
    }

    /// Runs a change that only the host of the room may make.
    pub fn host_action(
        &self,
        code: &str,
        host_token: Option<&str>,
        action: impl FnOnce(&mut Room) -> Result<(), GameError>,
    ) -> Result<RoomView, GameError> {
        let ((), view) = self.host_room(code, host_token)?.change(action)?;
        Ok(view)
    }

    // ---- helpers ----

    fn room(&self, code: &str) -> Result<Arc<LiveRoom>, GameError> {
        let code = code.trim().to_uppercase();
        lock(&self.rooms)
            .get(&code)
            .cloned()
            .ok_or_else(|| GameError::not_found(format!("Room {code} doesn't exist")))
    }

    fn host_room(&self, code: &str, host_token: Option<&str>) -> Result<Arc<LiveRoom>, GameError> {
        let host_token = self.host_auth.require_host(host_token)?;
        let live = self.room(code)?;
        if live.host_token != host_token {
            return Err(GameError::forbidden(format!(
                "You are not the host of room {}",
                live.view().code
            )));
        }
        Ok(live)
    }
}

fn random_code() -> String {
    (0..CODE_LENGTH)
        .map(|_| char::from(CODE_LETTERS[rand::random_range(0..CODE_LETTERS.len())]))
        .collect()
}
