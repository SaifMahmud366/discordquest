//! DiscordQuest – A standalone game process spoofer for Discord Quests.
//!
//! Written in Rust.

pub mod config;
pub mod discord_db;
pub mod errors;
pub mod faker;
pub mod net;
pub mod path_utils;
pub mod steam;
pub mod timer;
pub mod ui;
pub mod updater;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
