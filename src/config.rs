//! Central configuration for DiscordQuest.
//!
//! Settings resolution order:
//! 1. Embedded config baked into the end of a copied game executable
//!    (`__DISCORDQUEST_BAKED_CONFIG__<json>__DISCORDQUEST_BAKED_CONFIG__`)
//! 2. `settings.json` next to the executable (auto-created with defaults if missing)
//! 3. Built-in defaults

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use directories::UserDirs;
use serde::{Deserialize, Serialize};

use crate::path_utils::sanitize_relative_path;

// ── App identity ──────────────────────────────────────────────────────────────
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEVELOPER: &str = "Saif Mahmud";
pub const MAIN_EXE_NAME: &str = "discord_quest";

// ── GitHub repo (used by auto-updater) ────────────────────────────────────────
pub const GITHUB_REPO_OWNER: &str = "SaifMahmud366";
pub const GITHUB_REPO_NAME: &str = "discordquest";

// ── Network endpoints ─────────────────────────────────────────────────────────
pub const DISCORD_API_URL: &str = "https://discord.com/api/v9/applications/detectable";
pub const GITHUB_BACKUP_URL: &str =
    "https://gist.githubusercontent.com/Cynosphere/c1e77f77f0e565ddaac2822977961e76/raw/gameslist.json";
pub const STEAMCMD_API_URL: &str = "https://api.steamcmd.net/v1/info";
pub const STEAM_STORE_SEARCH_URL: &str = "https://store.steampowered.com/api/storesearch";

// ── HTTP & UX constants ───────────────────────────────────────────────────────
pub const REQUEST_TIMEOUT_SECS: u64 = 10;
pub const REQUEST_TIMEOUT_LONG_SECS: u64 = 20;
pub const SLEEP_SHORT_SECS: f64 = 1.0;
pub const SLEEP_LONG_SECS: f64 = 2.0;
pub const MAX_SEARCH_RESULTS: usize = 20;
pub const BAKED_CONFIG_MARKER: &[u8] = b"__DISCORDQUEST_BAKED_CONFIG__";

/// Discord API request headers matching the official web client.
pub fn discord_headers() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        ),
        ("Accept", "application/json"),
        ("Accept-Language", "en-US,en;q=0.9"),
        ("Referer", "https://discord.com/"),
        ("Origin", "https://discord.com"),
    ]
}

/// Returns the user's Desktop directory, falling back to `$HOME/Desktop` or `.`.
pub fn default_desktop_dir() -> PathBuf {
    if let Some(user_dirs) = UserDirs::new() {
        if let Some(desktop) = user_dirs.desktop_dir() {
            return desktop.to_path_buf();
        }
        return user_dirs.home_dir().join("Desktop");
    }
    PathBuf::from("Desktop")
}

/// Raw JSON schema for `settings.json` and embedded baked configs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsFile {
    #[serde(rename = "CHOSEN_FOLDER", default)]
    pub chosen_folder: Option<String>,

    #[serde(rename = "AUTO_DELETE", default)]
    pub auto_delete: Option<bool>,

    #[serde(rename = "TIMER_MINUTES", default)]
    pub timer_minutes: Option<u64>,

    #[serde(rename = "FAKE_EXE_DIR", default)]
    pub fake_exe_dir: Option<String>,

    #[serde(rename = "STEAM_MANIFEST_PATH", skip_serializing_if = "Option::is_none")]
    pub steam_manifest_path: Option<String>,
}

impl Default for SettingsFile {
    fn default() -> Self {
        let desktop_str = default_desktop_dir()
            .to_string_lossy()
            .replace('\\', "/");
        Self {
            chosen_folder: Some(desktop_str),
            auto_delete: Some(false),
            timer_minutes: Some(15),
            fake_exe_dir: None,
            steam_manifest_path: None,
        }
    }
}

/// Resolved runtime configuration.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub chosen_folder: PathBuf,
    pub auto_delete: bool,
    pub timer_minutes: u64,
    pub fake_exe_dir: String,
    pub steam_manifest_path: Option<PathBuf>,
}

impl AppConfig {
    pub fn from_settings(s: SettingsFile) -> Self {
        let chosen_folder = match s.chosen_folder {
            Some(ref val) if !val.trim().is_empty() && val.trim() != "Desktop" => {
                PathBuf::from(val)
            }
            _ => default_desktop_dir(),
        };

        let raw_fake_dir = s.fake_exe_dir.as_deref().unwrap_or("Win64");
        let fake_exe_dir = sanitize_relative_path(raw_fake_dir, "");

        let steam_manifest_path = s
            .steam_manifest_path
            .filter(|p| !p.trim().is_empty())
            .map(PathBuf::from);

        Self {
            chosen_folder,
            auto_delete: s.auto_delete.unwrap_or(false),
            timer_minutes: s.timer_minutes.unwrap_or(15),
            fake_exe_dir,
            steam_manifest_path,
        }
    }

    pub fn repo_url() -> String {
        format!("https://github.com/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}")
    }
}

/// Check if the currently running binary is a renamed/faked game copy.
pub fn is_faked_game() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let stem = exe
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    // Allow `discord_quest` as the main binary name.
    stem != MAIN_EXE_NAME && stem != "discordquest"
}

/// Attempt to read an embedded baked JSON config appended to the end of `exe_path`.
pub fn load_embedded_settings_from(exe_path: &Path) -> Option<SettingsFile> {
    let mut file = File::open(exe_path).ok()?;
    let file_size = file.seek(SeekFrom::End(0)).ok()?;
    let read_size = file_size.min(65_536);
    file.seek(SeekFrom::Start(file_size - read_size)).ok()?;

    let mut chunk = Vec::with_capacity(read_size as usize);
    file.read_to_end(&mut chunk).ok()?;

    extract_baked_config(&chunk)
}

fn extract_baked_config(chunk: &[u8]) -> Option<SettingsFile> {
    let marker = BAKED_CONFIG_MARKER;
    let last_end = rfind_subslice(chunk, marker)?;
    let before_last = &chunk[..last_end];
    let second_last_start = rfind_subslice(before_last, marker)?;
    let json_bytes = &before_last[second_last_start + marker.len()..];
    serde_json::from_slice(json_bytes).ok()
}

fn rfind_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .rposition(|window| window == needle)
}

/// Load settings from embedded trailer, `settings.json`, or built-in defaults.
pub fn load_config() -> AppConfig {
    if let Ok(exe_path) = std::env::current_exe() {
        // 1. Embedded baked config (highest priority — used by faked game copies)
        if let Some(embedded) = load_embedded_settings_from(&exe_path) {
            return AppConfig::from_settings(embedded);
        }

        // 2. settings.json next to executable
        if let Some(exe_dir) = exe_path.parent() {
            let json_path = exe_dir.join("settings.json");

            if !is_faked_game() && !json_path.exists() {
                if let Ok(default_json) = serde_json::to_string_pretty(&SettingsFile::default()) {
                    let _ = fs::write(&json_path, default_json);
                }
            }

            if json_path.exists() {
                if let Ok(raw) = fs::read_to_string(&json_path) {
                    if let Ok(parsed) = serde_json::from_str::<SettingsFile>(&raw) {
                        return AppConfig::from_settings(parsed);
                    }
                }
            }
        }
    }

    // 3. Fallback defaults
    AppConfig::from_settings(SettingsFile::default())
}

static CONFIG: OnceLock<AppConfig> = OnceLock::new();
static ACTIVE_STEAM_MANIFEST: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

/// Access the process-wide configuration (loaded once on first access).
pub fn get() -> &'static AppConfig {
    CONFIG.get_or_init(load_config)
}

/// Temporarily override `STEAM_MANIFEST_PATH` while baking a faked Steam executable.
pub fn set_active_steam_manifest(path: Option<PathBuf>) {
    let lock = ACTIVE_STEAM_MANIFEST.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = path;
    }
}

pub fn active_steam_manifest() -> Option<PathBuf> {
    let lock = ACTIVE_STEAM_MANIFEST.get_or_init(|| Mutex::new(None));
    lock.lock().ok().and_then(|g| g.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_baked_config() {
        let cfg = SettingsFile {
            chosen_folder: Some("C:/Users/Test/Desktop".to_string()),
            auto_delete: Some(true),
            timer_minutes: Some(25),
            fake_exe_dir: None,
            steam_manifest_path: Some("C:/Steam/steamapps/appmanifest_123.acf".to_string()),
        };
        let mut blob = b"FAKE_EXE_HEADER_DATA".to_vec();
        blob.extend_from_slice(BAKED_CONFIG_MARKER);
        blob.extend_from_slice(serde_json::to_vec(&cfg).unwrap().as_slice());
        blob.extend_from_slice(BAKED_CONFIG_MARKER);

        let parsed = extract_baked_config(&blob).expect("should parse baked config");
        assert_eq!(parsed.auto_delete, Some(true));
        assert_eq!(parsed.timer_minutes, Some(25));
        assert_eq!(
            parsed.steam_manifest_path.as_deref(),
            Some("C:/Steam/steamapps/appmanifest_123.acf")
        );
    }

    #[test]
    fn test_from_settings_defaults() {
        let cfg = AppConfig::from_settings(SettingsFile {
            chosen_folder: Some("Desktop".to_string()),
            auto_delete: None,
            timer_minutes: None,
            fake_exe_dir: Some("..\\Win64".to_string()),
            steam_manifest_path: None,
        });
        assert_eq!(cfg.auto_delete, false);
        assert_eq!(cfg.timer_minutes, 15);
        assert_eq!(cfg.fake_exe_dir, "Win64");
    }
}
