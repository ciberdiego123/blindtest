#[derive(Debug, PartialEq, Eq)]
pub enum GameError {
    /// A room or player that doesn't exist (or no longer exists after a restart).
    NotFound(String),
    /// Not allowed: wrong password, or not the host of this room.
    Forbidden(String),
    /// The action breaks a game rule, e.g. buzzing while buzzers are closed.
    RuleViolation(String),
}

impl GameError {
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::Forbidden(message.into())
    }

    pub fn rule(message: impl Into<String>) -> Self {
        Self::RuleViolation(message.into())
    }
}
