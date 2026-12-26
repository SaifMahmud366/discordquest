//! DiscordGamesDB – loads and searches the Discord-detectable games database.

use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config;
use crate::errors::QuestError;
use crate::faker::GameFaker;
use crate::net::fetch_json;
use crate::path_utils::sanitize_relative_path;
use crate::ui::{
    ask_confirm, loading_animation, print_boxed_title, print_color, prompt_line, wait_for_enter,
    Colors,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExecutableEntry {
    #[serde(default)]
    pub os: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameRecord {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub executables: Vec<ExecutableEntry>,
}

const SKIP_EXE_PATTERNS: &[&str] = &[
    "_be.exe", "_eac.exe", "launcher", "unins", "crash", "report", "update", "setup", "install",
];

pub struct DiscordGamesDB {
    pub games: Vec<GameRecord>,
    pub source: Option<String>,
}

impl DiscordGamesDB {
    /// Load games from the Discord Official API, falling back to the GitHub backup gist.
    pub fn load() -> Result<Self, QuestError> {
        let mut db = Self {
            games: Vec::new(),
            source: None,
        };

        print_color("\n[*] Loading games database...", Colors::YELLOW, false);
        if db.load_from_discord_api() {
            return Ok(db);
        }

        print_color(
            "[!] Discord API unavailable, using GitHub backup...",
            Colors::YELLOW,
            false,
        );
        if db.load_from_github() {
            return Ok(db);
        }

        Err(QuestError::DatabaseLoad(
            "Could not load games database from any source.".to_string(),
        ))
    }

    /// Construct a database directly from an in-memory game list (useful for testing).
    pub fn from_games(games: Vec<GameRecord>, source: impl Into<String>) -> Self {
        Self {
            games,
            source: Some(source.into()),
        }
    }

    fn load_from_discord_api(&mut self) -> bool {
        loading_animation("Connecting to Discord API", 1.0);
        let headers = config::discord_headers();
        match fetch_json::<Vec<GameRecord>>(config::DISCORD_API_URL, &headers, &[], None) {
            Ok(games) => {
                self.games = games;
                self.source = Some("Discord Official API".to_string());
                print_color(
                    &format!("[OK] Loaded {} games from Discord API", self.games.len()),
                    Colors::GREEN,
                    true,
                );
                print_color(
                    "[*] Using LIVE database (fresh from Discord's servers)",
                    Colors::CYAN,
                    false,
                );
                true
            }
            Err(e) => {
                print_color(
                    &format!("[!] Discord API error: {e}"),
                    Colors::YELLOW,
                    false,
                );
                false
            }
        }
    }

    fn load_from_github(&mut self) -> bool {
        loading_animation("Fetching GitHub backup", 1.0);
        match fetch_json::<Vec<GameRecord>>(
            config::GITHUB_BACKUP_URL,
            &[],
            &[],
            Some(config::REQUEST_TIMEOUT_LONG_SECS),
        ) {
            Ok(games) => {
                self.games = games;
                self.source = Some("GitHub Backup".to_string());
                print_color(
                    &format!("[OK] Loaded {} games from GitHub", self.games.len()),
                    Colors::GREEN,
                    true,
                );
                true
            }
            Err(e) => {
                print_color(
                    &format!("[ERROR] GitHub backup failed: {e}"),
                    Colors::RED,
                    false,
                );
                false
            }
        }
    }

    /// Search for games by name or alias, returning exact matches first (up to `MAX_SEARCH_RESULTS`).
    pub fn search_games(&self, query: &str) -> Vec<&GameRecord> {
        let query_lower = query.to_lowercase();
        let mut exact_ids = HashSet::new();
        let mut exact_order: Vec<&GameRecord> = Vec::new();
        let mut partial_ids = HashSet::new();
        let mut partial_order: Vec<&GameRecord> = Vec::new();

        for game in &self.games {
            if game.id.is_empty() {
                continue;
            }
            let name = game.name.to_lowercase();
            let is_exact =
                query_lower == name || game.aliases.iter().any(|a| a.to_lowercase() == query_lower);
            let is_partial = !is_exact
                && (name.contains(&query_lower)
                    || game
                        .aliases
                        .iter()
                        .any(|a| a.to_lowercase().contains(&query_lower)));

            if is_exact && exact_ids.insert(game.id.as_str()) {
                exact_order.push(game);
            } else if is_partial && partial_ids.insert(game.id.as_str()) {
                partial_order.push(game);
            }
        }

        let mut merged: Vec<&GameRecord> = exact_order;
        let seen: HashSet<&str> = merged.iter().map(|g| g.id.as_str()).collect();
        for g in partial_order {
            if !seen.contains(g.id.as_str()) {
                merged.push(g);
            }
        }
        merged.truncate(config::MAX_SEARCH_RESULTS);
        merged
    }

    fn filter_win32_exes(&self, game: &GameRecord, skip_patterns: bool) -> Vec<String> {
        let mut result = Vec::new();
        let mut seen = HashSet::new();

        for exe in &game.executables {
            if exe.os != "win32" {
                continue;
            }
            let raw = exe.name.strip_prefix('>').unwrap_or(&exe.name);
            let cleaned = sanitize_relative_path(raw, "");
            if cleaned.is_empty() || seen.contains(&cleaned) {
                continue;
            }
            let lower = cleaned.to_lowercase();
            if skip_patterns && SKIP_EXE_PATTERNS.iter().any(|p| lower.contains(p)) {
                continue;
            }
            seen.insert(cleaned.clone());
            result.push(cleaned);
        }

        result
    }

    pub fn get_win32_executable(&self, game: &GameRecord) -> Option<String> {
        self.filter_win32_exes(game, true).into_iter().next()
    }

    pub fn get_all_executables(&self, game: &GameRecord) -> Vec<String> {
        self.filter_win32_exes(game, false)
    }

    /// Unused helper kept for structural parity with Python's dict-based dedupe tests.
    #[allow(dead_code)]
    fn _index_by_id(&self) -> HashMap<&str, &GameRecord> {
        self.games.iter().map(|g| (g.id.as_str(), g)).collect()
    }
}

// ── Interactive UI ────────────────────────────────────────────────────────────

fn pick_discord_game<'a>(db: &'a DiscordGamesDB, query: &str) -> Option<&'a GameRecord> {
    loading_animation(&format!("Searching for '{query}'"), 0.8);
    let matches = db.search_games(query);
    if matches.is_empty() {
        print_color(
            &format!("\n[ERROR] No games found for '{query}'"),
            Colors::RED,
            false,
        );
        print_color(
            "[!] Try a different search term or abbreviation",
            Colors::YELLOW,
            false,
        );
        thread::sleep(Duration::from_secs_f64(config::SLEEP_LONG_SECS));
        return None;
    }

    println!(
        "\n{}{}Found {} game(s):{}\n",
        Colors::BOLD,
        Colors::GREEN,
        matches.len(),
        Colors::RESET
    );
    let sep = "─".repeat(75);
    println!("{}{sep}{}", Colors::GRAY, Colors::RESET);
    for (i, game) in matches.iter().enumerate() {
        let idx = i + 1;
        println!(
            "{}{}{idx:2}.{} {}{}{}",
            Colors::BOLD,
            Colors::CYAN,
            Colors::RESET,
            Colors::WHITE,
            game.name,
            Colors::RESET
        );
        if !game.aliases.is_empty() {
            let preview: Vec<&str> = game.aliases.iter().take(3).map(String::as_str).collect();
            let mut alias_str = preview.join(", ");
            if game.aliases.len() > 3 {
                alias_str.push_str(&format!(" (+{} more)", game.aliases.len() - 3));
            }
            println!("    {}Aliases: {alias_str}{}", Colors::GRAY, Colors::RESET);
        }
        println!("    {}ID: {}{}", Colors::GRAY, game.id, Colors::RESET);
        if idx < matches.len() {
            println!("{}{sep}{}", Colors::GRAY, Colors::RESET);
        }
    }
    println!();

    let raw = prompt_line(&format!(
        "{}Select [1-{}]{} (or 'back'): ",
        Colors::BOLD,
        matches.len(),
        Colors::RESET
    ));
    let lower = raw.to_lowercase();
    if matches!(lower.as_str(), "back" | "b" | "") {
        return None;
    }
    match raw.parse::<usize>() {
        Ok(n) if (1..=matches.len()).contains(&n) => Some(matches[n - 1]),
        _ => {
            print_color("\n[ERROR] Enter a valid number", Colors::RED, false);
            thread::sleep(Duration::from_secs_f64(config::SLEEP_SHORT_SECS));
            None
        }
    }
}

fn resolve_discord_exe(db: &DiscordGamesDB, game: &GameRecord) -> Option<String> {
    if let Some(exe_name) = db.get_win32_executable(game) {
        return Some(exe_name);
    }

    print_color(
        "\n[ERROR] No Windows executable found for this game",
        Colors::RED,
        false,
    );
    print_color(
        "[!] This game might not have a Windows version or executable data",
        Colors::YELLOW,
        false,
    );

    if ask_confirm("Enter executable name manually?") {
        let exe_name = prompt_line(&format!(
            "{}Executable name:{} ",
            Colors::BOLD,
            Colors::RESET
        ));
        if exe_name.is_empty() {
            print_color("\n[!] Operation cancelled", Colors::YELLOW, false);
            thread::sleep(Duration::from_secs_f64(config::SLEEP_SHORT_SECS));
            return None;
        }
        return Some(sanitize_relative_path(&exe_name, ""));
    }

    None
}

/// Interactive Discord database search mode.
pub fn database_mode(db: &DiscordGamesDB, faker: &mut GameFaker) {
    print_boxed_title("DATABASE SEARCH", 50, Colors::CYAN);
    let source = db.source.as_deref().unwrap_or("Unknown");
    print_color(&format!("[*] Database: {source}"), Colors::CYAN, false);
    print_color(
        &format!("[*] Total games available: {}", db.games.len()),
        Colors::GRAY,
        false,
    );
    print_color("\n[*] Search by name or abbreviation", Colors::CYAN, false);
    print_color(
        "[*] Examples: PUBG, Fortnite, League, Valorant, Minecraft",
        Colors::GRAY,
        false,
    );
    println!();

    let query = prompt_line(&format!(
        "{}Search{} (or 'back'): ",
        Colors::BOLD,
        Colors::RESET
    ));
    if matches!(query.to_lowercase().as_str(), "back" | "b" | "") {
        return;
    }

    let Some(selected) = pick_discord_game(db, &query) else {
        return;
    };

    loading_animation("Analysing game data", 0.8);
    let Some(exe_name) = resolve_discord_exe(db, selected) else {
        return;
    };

    let all_exes = db.get_all_executables(selected);
    let cfg = config::get();

    println!("\n{}Game Information:{}", Colors::BOLD, Colors::RESET);
    println!(
        "  Name:               {}{}{}",
        Colors::CYAN,
        selected.name,
        Colors::RESET
    );
    println!(
        "  ID:                 {}{}{}",
        Colors::GRAY,
        selected.id,
        Colors::RESET
    );
    println!(
        "  Primary Executable: {}{}{}",
        Colors::GREEN,
        exe_name,
        Colors::RESET
    );
    if all_exes.len() > 1 {
        let others: Vec<&str> = all_exes
            .iter()
            .skip(1)
            .take(2)
            .map(String::as_str)
            .collect();
        println!(
            "  {}Other executables: {}{}",
            Colors::GRAY,
            others.join(", "),
            Colors::RESET
        );
        if all_exes.len() > 3 {
            println!(
                "  {}(+{} more executables available){}",
                Colors::GRAY,
                all_exes.len() - 3,
                Colors::RESET
            );
        }
    }
    let display_path = faker.chosen_path.join(&cfg.fake_exe_dir).join(&exe_name);
    println!(
        "  Path: {}{}{}",
        Colors::GRAY,
        display_path.display(),
        Colors::RESET
    );

    if !ask_confirm("Create and launch?") {
        print_color("\n[!] Operation cancelled", Colors::YELLOW, false);
        thread::sleep(Duration::from_secs_f64(config::SLEEP_SHORT_SECS));
        return;
    }

    if let Some(result) = faker.create_fake_game(&exe_name) {
        println!();
        faker.launch_executable(&result);
        print_color(
            "\n[OK] Setup complete! Discord should detect the game.",
            Colors::GREEN,
            true,
        );
        print_color(
            "[!] IMPORTANT: Discord MUST be running for the spoofing to work",
            Colors::YELLOW,
            false,
        );
        print_color(
            "[*] Keep the process running until quest is complete",
            Colors::CYAN,
            false,
        );
        print_color(
            "[*] TIP: Run this tool again to emulate another game simultaneously!",
            Colors::MAGENTA,
            false,
        );
    }

    wait_for_enter("\nPress Enter to continue...");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_db() -> DiscordGamesDB {
        DiscordGamesDB::from_games(
            vec![
                GameRecord {
                    id: "1".into(),
                    name: "Counter-Strike 2".into(),
                    aliases: vec!["CS2".into()],
                    executables: vec![
                        ExecutableEntry {
                            os: "linux".into(),
                            name: "cs2".into(),
                        },
                        ExecutableEntry {
                            os: "win32".into(),
                            name: ">win64/cs2.exe".into(),
                        },
                        ExecutableEntry {
                            os: "win32".into(),
                            name: "cs2_eac.exe".into(),
                        },
                    ],
                },
                GameRecord {
                    id: "2".into(),
                    name: "Counter".into(),
                    aliases: vec![],
                    executables: vec![],
                },
            ],
            "Test",
        )
    }

    #[test]
    fn test_search_exact_before_partial() {
        let db = sample_db();
        let results = db.search_games("counter");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].name, "Counter");
        assert_eq!(results[1].name, "Counter-Strike 2");
    }

    #[test]
    fn test_win32_exe_filtering() {
        let db = sample_db();
        let cs2 = &db.games[0];
        assert_eq!(
            db.get_win32_executable(cs2).as_deref(),
            Some("win64/cs2.exe")
        );
        assert_eq!(
            db.get_all_executables(cs2),
            vec!["win64/cs2.exe", "cs2_eac.exe"]
        );
    }
}
