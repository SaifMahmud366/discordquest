//! Steam Quest Mode helpers: registry detection, SteamCMD API, Store search,
//! `appmanifest_<appid>.acf` generation, and interactive quest mode UI.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config;
use crate::faker::GameFaker;
use crate::net::fetch_json;
use crate::path_utils::{sanitize_filename, sanitize_path_segment, sanitize_relative_path};
use crate::ui::{
    ask_confirm, loading_animation, print_boxed_title, print_color, prompt_line, wait_for_enter,
    Colors,
};

#[derive(Debug, Clone)]
pub struct SteamAppInfo {
    pub name: String,
    pub installdir: String,
    pub executable: String,
    pub depot_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SteamStoreItem {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
struct SteamStoreSearchResponse {
    #[serde(default)]
    items: Vec<SteamStoreItem>,
}

#[derive(Debug, Clone, Default)]
pub struct SteamLaunchEntry {
    pub executable: String,
    pub oslist: String,
}

pub type SteamLaunchMap = BTreeMap<String, SteamLaunchEntry>;

// ── Registry helpers ──────────────────────────────────────────────────────────

#[cfg(windows)]
pub fn get_steam_path() -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey(r"Software\Valve\Steam") {
        if let Ok(val) = key.get_value::<String, _>("SteamPath") {
            return Some(PathBuf::from(val));
        }
    }

    let fallback = PathBuf::from("C:/Program Files (x86)/Steam");
    fallback.exists().then_some(fallback)
}

#[cfg(not(windows))]
pub fn get_steam_path() -> Option<PathBuf> {
    None
}

#[cfg(windows)]
pub fn get_steam_user_id() -> String {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey(r"Software\Valve\Steam\ActiveProcess") {
        if let Ok(val) = key.get_value::<u32, _>("ActiveUser") {
            let steam_id_64 = (val as u64) + 76_561_197_960_265_728u64;
            return steam_id_64.to_string();
        }
    }
    "0".to_string()
}

#[cfg(not(windows))]
pub fn get_steam_user_id() -> String {
    "0".to_string()
}

// ── API helpers ───────────────────────────────────────────────────────────────

fn pick_windows_exe(launch: &SteamLaunchMap) -> Option<String> {
    for entry in launch.values() {
        if (entry.oslist.contains("windows") || entry.oslist.is_empty())
            && entry.executable.ends_with(".exe")
        {
            return Some(entry.executable.replace('\\', "/"));
        }
    }
    None
}

pub fn resolve_executable(appid: u64, installdir: &str, launch: &SteamLaunchMap) -> String {
    // FC 27 launches through EA's URI, so Steam's launch data does not expose its game EXE.
    if appid == 4_080_220 {
        return "fc27.exe".to_string();
    }

    let exe = pick_windows_exe(launch).unwrap_or_else(|| {
        let last = installdir.split('/').next_back().unwrap_or(installdir);
        format!("{last}.exe")
    });
    sanitize_relative_path(&exe, "")
}

pub fn fetch_steam_app_info(appid: u64) -> Option<SteamAppInfo> {
    let url = format!("{}/{appid}", config::STEAMCMD_API_URL);
    loading_animation(&format!("Fetching Steam app info for {appid}"), 1.2);

    let data: Value = match fetch_json(&url, &[], &[], None) {
        Ok(v) => v,
        Err(e) => {
            print_color(
                &format!("[!] SteamCMD API error: {e}"),
                Colors::YELLOW,
                false,
            );
            return None;
        }
    };

    let app_data = data
        .get("data")
        .and_then(|d| d.get(appid.to_string()))
        .unwrap_or(&Value::Null);

    let fallback_name = format!("App {appid}");
    let raw_name = app_data
        .get("common")
        .and_then(|c| c.get("name"))
        .and_then(Value::as_str)
        .unwrap_or(&fallback_name);
    let name = sanitize_filename(raw_name, "");

    let raw_installdir = app_data
        .get("config")
        .and_then(|c| c.get("installdir"))
        .and_then(Value::as_str)
        .unwrap_or(raw_name);
    let cleaned_installdir = sanitize_path_segment(raw_installdir, "");
    let installdir = if cleaned_installdir.is_empty() {
        name.clone()
    } else {
        cleaned_installdir
    };

    let mut launch_map = SteamLaunchMap::new();
    if let Some(obj) = app_data
        .get("config")
        .and_then(|c| c.get("launch"))
        .and_then(Value::as_object)
    {
        for (k, v) in obj {
            let executable = v
                .get("executable")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let oslist = v
                .get("config")
                .and_then(|c| c.get("oslist"))
                .and_then(Value::as_str)
                .unwrap_or("windows")
                .to_string();
            launch_map.insert(k.clone(), SteamLaunchEntry { executable, oslist });
        }
    }

    let executable = resolve_executable(appid, &installdir, &launch_map);

    let depot_id = app_data
        .get("depots")
        .and_then(Value::as_object)
        .and_then(|depots| {
            depots
                .keys()
                .find(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_digit()))
                .cloned()
        });

    Some(SteamAppInfo {
        name,
        installdir,
        executable,
        depot_id,
    })
}

pub fn search_steam_games(query: &str) -> Vec<SteamStoreItem> {
    loading_animation(&format!("Searching Steam for '{query}'"), 1.0);
    let params = [("term", query), ("l", "english"), ("cc", "US")];
    match fetch_json::<SteamStoreSearchResponse>(config::STEAM_STORE_SEARCH_URL, &[], &params, None)
    {
        Ok(resp) => resp.items,
        Err(e) => {
            print_color(
                &format!("[!] Steam search error: {e}"),
                Colors::YELLOW,
                false,
            );
            Vec::new()
        }
    }
}

// ── Appmanifest generation ────────────────────────────────────────────────────

pub fn render_appmanifest(
    appid: u64,
    name: &str,
    installdir: &str,
    steam_path: &Path,
    owner: &str,
    depot_id: Option<&str>,
) -> String {
    let launcher = steam_path
        .join("steam.exe")
        .to_string_lossy()
        .replace('/', "\\\\");

    let staged = match depot_id {
        Some(id) => format!(
            "\n\t\t\"{id}\"\n\t\t{{\n\t\t\t\"manifest\"\t\t\"0\"\n\t\t\t\"size\"\t\t\"1073741824\"\n\t\t\t\"dlcappid\"\t\t\"0\"\n\t\t}}"
        ),
        None => String::new(),
    };

    format!(
        "\"AppState\"\n\
{{\n\
\t\"appid\"\t\t\"{appid}\"\n\
\t\"universe\"\t\t\"1\"\n\
\t\"LauncherPath\"\t\t\"{launcher}\"\n\
\t\"name\"\t\t\"{name}\"\n\
\t\"StateFlags\"\t\t\"1026\"\n\
\t\"installdir\"\t\t\"{installdir}\"\n\
\t\"LastUpdated\"\t\t\"0\"\n\
\t\"LastPlayed\"\t\t\"0\"\n\
\t\"SizeOnDisk\"\t\t\"0\"\n\
\t\"StagingSize\"\t\t\"1073741824\"\n\
\t\"buildid\"\t\t\"0\"\n\
\t\"LastOwner\"\t\t\"{owner}\"\n\
\t\"DownloadType\"\t\t\"1\"\n\
\t\"UpdateResult\"\t\t\"4\"\n\
\t\"BytesToDownload\"\t\t\"1073741824\"\n\
\t\"BytesDownloaded\"\t\t\"27262976\"\n\
\t\"BytesToStage\"\t\t\"1073741824\"\n\
\t\"BytesStaged\"\t\t\"27262976\"\n\
\t\"TargetBuildID\"\t\t\"0\"\n\
\t\"AutoUpdateBehavior\"\t\t\"0\"\n\
\t\"AllowOtherDownloadsWhileRunning\"\t\t\"0\"\n\
\t\"ScheduledAutoUpdate\"\t\t\"0\"\n\
\t\"InstalledDepots\"\n\
\t{{\n\
\t}}\n\
\t\"StagedDepots\"\n\
\t{{{staged}\n\
\t}}\n\
\t\"UserConfig\"\n\
\t{{\n\
\t}}\n\
\t\"MountedConfig\"\n\
\t{{\n\
\t}}\n\
}}\n"
    )
}

pub fn generate_appmanifest(
    appid: u64,
    name: &str,
    installdir: &str,
    steam_path: &Path,
    depot_id: Option<&str>,
) -> Option<PathBuf> {
    let owner = get_steam_user_id();
    let content = render_appmanifest(appid, name, installdir, steam_path, &owner, depot_id);
    let acf_path = steam_path
        .join("steamapps")
        .join(format!("appmanifest_{appid}.acf"));

    if let Some(parent) = acf_path.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            print_color(
                &format!("[ERROR] Failed to write appmanifest: {e}"),
                Colors::RED,
                true,
            );
            return None;
        }
    }

    match fs::write(&acf_path, content) {
        Ok(()) => {
            print_color(
                &format!("[OK] Created appmanifest: {}", acf_path.display()),
                Colors::GREEN,
                true,
            );
            Some(acf_path)
        }
        Err(e) => {
            print_color(
                &format!("[ERROR] Failed to write appmanifest: {e}"),
                Colors::RED,
                true,
            );
            None
        }
    }
}

// ── Interactive UI ────────────────────────────────────────────────────────────

fn resolve_steam_path() -> Option<PathBuf> {
    if let Some(path) = get_steam_path() {
        if path.exists() {
            return Some(path);
        }
    }

    print_color(
        "[!] Could not locate Steam automatically.",
        Colors::YELLOW,
        false,
    );
    let manual = prompt_line(&format!(
        "{}Enter Steam path manually{} (e.g. C:/Program Files (x86)/Steam): ",
        Colors::BOLD,
        Colors::RESET
    ));
    if manual.is_empty() {
        print_color("[!] No Steam path provided. Aborting.", Colors::RED, false);
        return None;
    }
    Some(PathBuf::from(manual))
}

fn pick_steam_game(query: &str) -> Option<SteamStoreItem> {
    let results = search_steam_games(query);
    if results.is_empty() {
        print_color(
            &format!("\n[ERROR] No results found for '{query}'"),
            Colors::RED,
            false,
        );
        print_color("[!] Try a different search term", Colors::YELLOW, false);
        thread::sleep(Duration::from_secs_f64(config::SLEEP_LONG_SECS));
        return None;
    }

    println!(
        "\n{}{}Found {} result(s):{}\n",
        Colors::BOLD,
        Colors::GREEN,
        results.len(),
        Colors::RESET
    );
    let sep = "─".repeat(60);
    println!("{}{sep}{}", Colors::GRAY, Colors::RESET);
    for (i, game) in results.iter().enumerate() {
        let idx = i + 1;
        println!(
            "  {}{}{idx:2}.{} {}{}{}  {}(AppID: {}){}",
            Colors::BOLD,
            Colors::CYAN,
            Colors::RESET,
            Colors::WHITE,
            game.name,
            Colors::RESET,
            Colors::GRAY,
            game.id,
            Colors::RESET
        );
        if idx < results.len() {
            println!("{}{sep}{}", Colors::GRAY, Colors::RESET);
        }
    }
    println!();

    let raw = prompt_line(&format!(
        "{}Select [1-{}]{} (or 'back'): ",
        Colors::BOLD,
        results.len(),
        Colors::RESET
    ));
    if matches!(raw.to_lowercase().as_str(), "back" | "b" | "") {
        return None;
    }
    match raw.parse::<usize>() {
        Ok(n) if (1..=results.len()).contains(&n) => Some(results[n - 1].clone()),
        _ => {
            print_color("[ERROR] Invalid selection.", Colors::RED, false);
            thread::sleep(Duration::from_secs_f64(config::SLEEP_SHORT_SECS));
            None
        }
    }
}

fn prompt_app_info_manually(appid: u64) -> SteamAppInfo {
    print_color(
        "[!] Could not fetch app info automatically.",
        Colors::YELLOW,
        false,
    );
    print_color("[*] Enter details manually:", Colors::CYAN, false);

    let name_raw = prompt_line(&format!("  {}Game name{}: ", Colors::BOLD, Colors::RESET));
    let install_raw = prompt_line(&format!(
        "  {}Install dir{} (folder in steamapps/common): ",
        Colors::BOLD,
        Colors::RESET
    ));
    let exe_raw = prompt_line(&format!(
        "  {}Executable{} (e.g. Bin/Game.exe): ",
        Colors::BOLD,
        Colors::RESET
    ));

    let name = if name_raw.is_empty() {
        format!("App {appid}")
    } else {
        name_raw
    };
    let installdir = if install_raw.is_empty() {
        format!("App{appid}")
    } else {
        install_raw
    };
    let executable = if exe_raw.is_empty() {
        "Game.exe".to_string()
    } else {
        exe_raw
    };

    SteamAppInfo {
        name: sanitize_filename(&name, ""),
        installdir: sanitize_path_segment(&installdir, ""),
        executable: sanitize_relative_path(&executable, ""),
        depot_id: None,
    }
}

/// Interactive Steam Quest Mode.
pub fn steam_quest_mode(faker: &mut GameFaker) {
    print_boxed_title("STEAM QUEST MODE", 55, Colors::CYAN);
    print_color(
        "[*] This mode generates a fake Steam appmanifest + exe",
        Colors::CYAN,
        false,
    );
    print_color(
        "[*] Required for games that verify Steam ownership (Marathon, Toxic Commando…)",
        Colors::GRAY,
        false,
    );
    print_color(
        "[*] Search by name — demos and DLCs are separate, pick the right one!",
        Colors::YELLOW,
        false,
    );
    println!();

    let Some(steam_path) = resolve_steam_path() else {
        return;
    };
    print_color(
        &format!("[OK] Steam found at: {}", steam_path.display()),
        Colors::GREEN,
        false,
    );

    let query = prompt_line(&format!(
        "\n{}Search game{} (or 'back'): ",
        Colors::BOLD,
        Colors::RESET
    ));
    if matches!(query.to_lowercase().as_str(), "back" | "b" | "") {
        return;
    }

    let Some(game) = pick_steam_game(&query) else {
        return;
    };

    let appid = game.id.max(0) as u64;
    print_color(
        &format!("\n[OK] Selected: {} (AppID: {appid})", game.name),
        Colors::GREEN,
        true,
    );

    let mut info = fetch_steam_app_info(appid).unwrap_or_else(|| prompt_app_info_manually(appid));

    println!("\n{}Detected info:{}", Colors::BOLD, Colors::RESET);
    println!(
        "  Name:        {}{}{}",
        Colors::CYAN,
        info.name,
        Colors::RESET
    );
    println!(
        "  Install dir: {}{}{}",
        Colors::CYAN,
        info.installdir,
        Colors::RESET
    );
    println!(
        "  Executable:  {}{}{}",
        Colors::CYAN,
        info.executable,
        Colors::RESET
    );

    let override_exe = prompt_line(&format!(
        "\n{}Override executable path?{} [leave empty to keep]: ",
        Colors::BOLD,
        Colors::RESET
    ));
    if !override_exe.is_empty() {
        info.executable = sanitize_relative_path(&override_exe, "");
    }
    info.installdir = sanitize_path_segment(&info.installdir, "");

    let mut fake_exe_path = steam_path
        .join("steamapps")
        .join("common")
        .join(&info.installdir);
    for seg in info.executable.split('/') {
        if !seg.is_empty() {
            fake_exe_path.push(seg);
        }
    }

    let manifest_preview = steam_path
        .join("steamapps")
        .join(format!("appmanifest_{appid}.acf"));

    println!("\n{}Summary:{}", Colors::BOLD, Colors::RESET);
    println!(
        "  AppManifest: {}{}{}",
        Colors::GRAY,
        manifest_preview.display(),
        Colors::RESET
    );
    println!(
        "  Fake exe:    {}{}{}",
        Colors::GRAY,
        fake_exe_path.display(),
        Colors::RESET
    );

    if !ask_confirm("Create and launch?") {
        print_color("\n[!] Operation cancelled.", Colors::YELLOW, false);
        thread::sleep(Duration::from_secs_f64(config::SLEEP_SHORT_SECS));
        return;
    }

    let Some(acf) = generate_appmanifest(
        appid,
        &info.name,
        &info.installdir,
        &steam_path,
        info.depot_id.as_deref(),
    ) else {
        print_color(
            "[ERROR] Failed to create appmanifest. Aborting.",
            Colors::RED,
            false,
        );
        thread::sleep(Duration::from_secs_f64(config::SLEEP_SHORT_SECS));
        return;
    };

    faker.register_created_file(acf.clone());

    let exe_label = info
        .executable
        .split('/')
        .next_back()
        .unwrap_or(&info.executable);
    loading_animation(&format!("Creating {exe_label}"), 0.8);

    config::set_active_steam_manifest(Some(acf));
    let copy_result = faker.copy_exe_to(&fake_exe_path);
    config::set_active_steam_manifest(None);

    match copy_result {
        Ok(()) => {
            print_color(
                &format!("[OK] Created: {}", fake_exe_path.display()),
                Colors::GREEN,
                true,
            );
        }
        Err(e) => {
            print_color(
                &format!("[ERROR] Failed to copy exe: {e}"),
                Colors::RED,
                true,
            );
            thread::sleep(Duration::from_secs_f64(config::SLEEP_SHORT_SECS));
            return;
        }
    }

    println!();
    faker.launch_executable(&fake_exe_path);
    print_color("\n[OK] Steam Quest setup complete!", Colors::GREEN, true);
    print_color(
        "[!] Discord MUST be running for detection to work.",
        Colors::YELLOW,
        false,
    );
    print_color(
        "[*] Keep the process running until the quest is done.",
        Colors::CYAN,
        false,
    );
    wait_for_enter("\nPress Enter to continue...");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_executable_fc27_special_case() {
        let map = SteamLaunchMap::new();
        assert_eq!(resolve_executable(4_080_220, "FC27", &map), "fc27.exe");
    }

    #[test]
    fn test_resolve_executable_picks_windows_exe() {
        let mut map = SteamLaunchMap::new();
        map.insert(
            "0".into(),
            SteamLaunchEntry {
                executable: "game_linux".into(),
                oslist: "linux".into(),
            },
        );
        map.insert(
            "1".into(),
            SteamLaunchEntry {
                executable: r"Bin\Win64\Game.exe".into(),
                oslist: "windows".into(),
            },
        );
        assert_eq!(
            resolve_executable(123, "MyGame", &map),
            "Bin/Win64/Game.exe"
        );
    }

    #[test]
    fn test_render_appmanifest_with_depot() {
        let acf = render_appmanifest(
            42,
            "Test Game",
            "TestGame",
            Path::new("C:/Steam"),
            "76561197960265728",
            Some("43"),
        );
        assert!(acf.contains("\"appid\"\t\t\"42\""));
        assert!(acf.contains("\"StateFlags\"\t\t\"1026\""));
        assert!(acf.contains("\"43\""));
    }
}
