//! Custom error types for DiscordQuest.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum QuestError {
    #[error("{0}")]
    Network(String),

    #[error("Steam installation could not be located: {0}")]
    SteamNotFound(String),

    #[error("{0}")]
    DatabaseLoad(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
