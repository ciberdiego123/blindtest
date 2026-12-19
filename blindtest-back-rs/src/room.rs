use std::{cmp::Reverse, collections::HashSet};

use jiff::Timestamp;
use serde::Serialize;

use crate::{error::GameError, random_id};

const MAX_NAME_LENGTH: usize = 20;
const MAX_PLAYERS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum RoundState {
    /// Room created, no song started yet.
    Waiting,
    /// A song is playing and guests can buzz.
    Open,
    /// Someone buzzed; every buzzer is locked until the host judges the answer.
    Locked,
    /// The song is over (found or skipped); waiting for the next one.
    Revealed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum BuzzResult {
    Pending,
    Correct,
    Wrong,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub id: String,
    /// Secret the guest's phone keeps to prove who it is. Never sent to other players.
    pub token: String,
    pub name: String,
    pub score: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Buzz {
    pub player_id: String,
    pub name: String,
    pub at: Timestamp,
    pub result: BuzzResult,
}

/// The rules of one game. `RoomService` applies changes one at a time, so when
/// two guests buzz at the same moment only the first one wins.
pub struct Room {
    code: String,
    /// In the order they joined.
    players: Vec<Player>,
    buzzes: Vec<Buzz>,
    locked_out: HashSet<String>,
    state: RoundState,
    song_number: u32,
}

impl Room {
    pub fn new(code: String) -> Self {
        Self {
            code,
            players: Vec::new(),
            buzzes: Vec::new(),
            locked_out: HashSet::new(),
            state: RoundState::Waiting,
            song_number: 0,
        }
    }

    pub fn add_player(&mut self, raw_name: &str) -> Result<Player, GameError> {
        let name = raw_name.trim();
        if name.is_empty() {
            return Err(GameError::rule("Please enter a name"));
        }
        // Counted like JavaScript does, to agree with the maxLength of the name field
        if name.encode_utf16().count() > MAX_NAME_LENGTH {
            return Err(GameError::rule(format!(
                "Name must be at most {MAX_NAME_LENGTH} characters"
            )));
        }
        let lowercase = name.to_lowercase();
        if self
            .players
            .iter()
            .any(|p| p.name.to_lowercase() == lowercase)
        {
            return Err(GameError::rule(format!(
                "Someone is already called {name} in this room"
            )));
        }
        if self.players.len() >= MAX_PLAYERS {
            return Err(GameError::rule("This room is full"));
        }
        let player = Player {
            id: random_id::<8>(),
            token: random_id::<24>(),
            name: name.to_owned(),
            score: 0,
        };
        self.players.push(player.clone());
        Ok(player)
    }

    pub fn player_by_token(&self, token: &str) -> Result<&Player, GameError> {
        self.players
            .iter()
            .find(|p| p.token == token)
            .ok_or_else(|| {
                GameError::not_found(format!("You are not in room {}. Join again.", self.code))
            })
    }

    pub fn buzz(&mut self, player_token: &str) -> Result<(), GameError> {
        let player = self.player_by_token(player_token)?;
        match self.state {
            RoundState::Locked => return Err(GameError::rule("Too late, someone buzzed first")),
            RoundState::Waiting | RoundState::Revealed => {
                return Err(GameError::rule("Buzzers are closed"));
            }
            RoundState::Open => {}
        }
        if self.locked_out.contains(&player.id) {
            return Err(GameError::rule("You already had a go on this song"));
        }
        let buzz = Buzz {
            player_id: player.id.clone(),
            name: player.name.clone(),
            at: Timestamp::now(),
            result: BuzzResult::Pending,
        };
        self.buzzes.push(buzz);
        self.state = RoundState::Locked;
        Ok(())
    }

    /// Starts the first song, or moves on to the next one.
    pub fn next_song(&mut self) -> Result<(), GameError> {
        self.song_number += 1;
        self.buzzes.clear();
        self.locked_out.clear();
        self.state = RoundState::Open;
        Ok(())
    }

    pub fn mark_correct(&mut self) -> Result<(), GameError> {
        let player_id = self.judge(BuzzResult::Correct)?;
        if let Some(player) = self.players.iter_mut().find(|p| p.id == player_id) {
            player.score = player.score.saturating_add(1);
        }
        self.state = RoundState::Revealed;
        Ok(())
    }

    /// The player who buzzed is out for this song; everyone else can buzz again.
    pub fn mark_wrong(&mut self) -> Result<(), GameError> {
        let player_id = self.judge(BuzzResult::Wrong)?;
        self.locked_out.insert(player_id);
        let everyone_out = self.players.iter().all(|p| self.locked_out.contains(&p.id));
        self.state = if everyone_out {
            RoundState::Revealed
        } else {
            RoundState::Open
        };
        Ok(())
    }

    /// Ends the song without anyone scoring (nobody found it).
    pub fn skip_song(&mut self) -> Result<(), GameError> {
        if !matches!(self.state, RoundState::Open | RoundState::Locked) {
            return Err(GameError::rule("No song is playing"));
        }
        for buzz in &mut self.buzzes {
            if buzz.result == BuzzResult::Pending {
                buzz.result = BuzzResult::Wrong;
            }
        }
        self.state = RoundState::Revealed;
        Ok(())
    }

    pub fn adjust_score(&mut self, player_id: &str, delta: i32) -> Result<(), GameError> {
        let index = self.player_index(player_id)?;
        let player = &mut self.players[index];
        player.score = player.score.saturating_add(delta);
        Ok(())
    }

    pub fn remove_player(&mut self, player_id: &str) -> Result<(), GameError> {
        let index = self.player_index(player_id)?;
        self.players.remove(index);
        self.locked_out.remove(player_id);
        // If they had just buzzed, give the others their buzzers back
        if self.state == RoundState::Locked
            && self.buzzes.pop_if(|b| b.player_id == player_id).is_some()
        {
            self.state = RoundState::Open;
        }
        Ok(())
    }

    pub fn view(&self, version: u64) -> RoomView {
        let mut players: Vec<PlayerView> = self
            .players
            .iter()
            .map(|p| PlayerView {
                id: p.id.clone(),
                name: p.name.clone(),
                score: p.score,
                locked_out: self.locked_out.contains(&p.id),
            })
            .collect();
        players.sort_by_key(|p| Reverse(p.score)); // stable: ties keep join order
        RoomView {
            code: self.code.clone(),
            state: self.state,
            song_number: self.song_number,
            version,
            players,
            buzzes: self.buzzes.clone(),
        }
    }

    /// Records the host's verdict on the pending buzz and returns who buzzed.
    fn judge(&mut self, result: BuzzResult) -> Result<String, GameError> {
        match self.buzzes.last_mut() {
            Some(buzz) if self.state == RoundState::Locked => {
                buzz.result = result;
                Ok(buzz.player_id.clone())
            }
            _ => Err(GameError::rule("Nobody has buzzed")),
        }
    }

    fn player_index(&self, player_id: &str) -> Result<usize, GameError> {
        self.players
            .iter()
            .position(|p| p.id == player_id)
            .ok_or_else(|| GameError::not_found("Player not found"))
    }
}

/// What every screen in the room sees. Contains no secrets.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomView {
    pub code: String,
    pub state: RoundState,
    pub song_number: u32,
    /// Goes up with every change, so screens can ignore out-of-date responses.
    pub version: u64,
    pub players: Vec<PlayerView>,
    pub buzzes: Vec<Buzz>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub id: String,
    pub name: String,
    pub score: i32,
    pub locked_out: bool,
}
