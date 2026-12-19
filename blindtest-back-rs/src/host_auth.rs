use std::{collections::HashSet, sync::Mutex, time::Duration};

use subtle::ConstantTimeEq;

use crate::{error::GameError, lock, random_id};

const FAILED_LOGIN_DELAY: Duration = Duration::from_millis(750);

/// Checks the host password and remembers the sessions it handed out (in memory).
pub struct HostAuth {
    password: String,
    sessions: Mutex<HashSet<String>>,
}

impl HostAuth {
    pub fn new(password: String) -> Self {
        Self {
            password,
            sessions: Mutex::default(),
        }
    }

    pub async fn login(&self, attempt: &str) -> Result<String, GameError> {
        if !bool::from(attempt.as_bytes().ct_eq(self.password.as_bytes())) {
            // Slows down password guessing, without holding up other players
            tokio::time::sleep(FAILED_LOGIN_DELAY).await;
            return Err(GameError::forbidden("Wrong password"));
        }
        let token = random_id::<24>();
        lock(&self.sessions).insert(token.clone());
        Ok(token)
    }

    /// Returns the token if it belongs to a logged-in host.
    pub fn require_host<'a>(&self, token: Option<&'a str>) -> Result<&'a str, GameError> {
        token
            .filter(|token| lock(&self.sessions).contains(*token))
            .ok_or_else(|| GameError::forbidden("Please log in as host again"))
    }
}
