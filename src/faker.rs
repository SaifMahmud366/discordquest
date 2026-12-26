//! GameFaker – copies this executable under a game's process name, bakes
//! runtime settings into the binary trailer, launches it detached, and handles
//! cleanup when `AUTO_DELETE` is enabled.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::config::{self, SettingsFile, BAKED_CONFIG_MARKER};
use crate::errors::QuestError;
use crate::path_utils::sanitize_relative_path;
use crate::ui::{
    ask_confirm, loading_animation, print_boxed_title, print_color, prompt_line, wait_for_enter,
    Colors,
};

pub struct GameFaker {
    source_exe: PathBuf,
    pub chosen_path: PathBuf,
    created_files: Vec<PathBuf>,
    created_dirs: Vec<PathBuf>,
    processes: Vec<Child>,
}

impl GameFaker {
    pub fn new() -> Self {
        let source_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("discord_quest"));
        Self {
            source_exe,
            chosen_path: config::get().chosen_folder.clone(),
            created_files: Vec::new(),
            created_dirs: Vec::new(),
            processes: Vec::new(),
        }
    }

    pub fn register_created_file(&mut self, path: PathBuf) {
        self.created_files.push(path);
    }

    pub fn register_parent_dirs(&mut self, path: &Path, limit_dir: &Path) {
        let limit_resolved =
            fs::canonicalize(limit_dir).unwrap_or_else(|_| limit_dir.to_path_buf());
        let mut current = path.parent();

        while let Some(dir) = current {
            let dir_resolved = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
            if dir_resolved == limit_resolved {
                break;
            }
            if !self.created_dirs.iter().any(|d| d == dir) {
                self.created_dirs.push(dir.to_path_buf());
            }
            current = dir.parent();
        }
    }

    /// Copy the current executable to `target_path` and append baked JSON settings.
    pub fn copy_exe_to(&mut self, target_path: &Path) -> Result<(), QuestError> {
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent)?;
        }

        fs::copy(&self.source_exe, target_path)?;
        self.register_created_file(target_path.to_path_buf());

        // Determine directory cleanup boundary (steamapps/common vs chosen_folder)
        let target_str = target_path.to_string_lossy().replace('\\', "/");
        let limit_dir = if let Some(idx) = target_str.find("steamapps/common") {
            PathBuf::from(&target_str[..idx + "steamapps/common".len()])
        } else {
            self.chosen_path.clone()
        };
        self.register_parent_dirs(target_path, &limit_dir);

        // Bake config trailer onto the copied binary so it runs standalone
        let cfg = config::get();
        let manifest_path = config::active_steam_manifest()
            .or_else(|| cfg.steam_manifest_path.clone())
            .map(|p| p.to_string_lossy().replace('\\', "/"));

        let baked = SettingsFile {
            chosen_folder: Some(cfg.chosen_folder.to_string_lossy().replace('\\', "/")),
            auto_delete: Some(cfg.auto_delete),
            timer_minutes: Some(cfg.timer_minutes),
            fake_exe_dir: Some(cfg.fake_exe_dir.clone()),
            steam_manifest_path: manifest_path,
        };

        if let Ok(json_bytes) = serde_json::to_vec(&baked) {
            if let Ok(mut file) = OpenOptions::new().append(true).open(target_path) {
                let _ = file.write_all(BAKED_CONFIG_MARKER);
                let _ = file.write_all(&json_bytes);
                let _ = file.write_all(BAKED_CONFIG_MARKER);
            }
        }

        Ok(())
    }

    /// Create a fake game executable under `<CHOSEN_FOLDER>/<FAKE_EXE_DIR>/`.
    pub fn create_fake_game(&mut self, exe_name: &str) -> Option<PathBuf> {
        let mut clean_name = sanitize_relative_path(exe_name, "");
        if !clean_name.to_lowercase().ends_with(".exe") {
            clean_name.push_str(".exe");
        }
        let target_path = self
            .chosen_path
            .join(&config::get().fake_exe_dir)
            .join(&clean_name);

        let display_file = clean_name.split('/').next_back().unwrap_or(&clean_name);
        loading_animation(&format!("Creating {display_file}"), 0.8);

        match self.copy_exe_to(&target_path) {
            Ok(()) => {
                print_color(
                    &format!("[OK] Created: {}", target_path.display()),
                    Colors::GREEN,
                    true,
                );
                Some(target_path)
            }
            Err(e) => {
                print_color(
                    &format!("[ERROR] Failed to create executable: {e}"),
                    Colors::RED,
                    true,
                );
                print_color(
                    "[!] Check file permissions or disk space",
                    Colors::YELLOW,
                    false,
                );
                None
            }
        }
    }

    /// Launch the fake game process detached in the background.
    pub fn launch_executable(&mut self, exe_path: &Path) -> bool {
        loading_animation("Launching process", 0.8);

        let mut cmd = Command::new(exe_path);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            cmd.creation_flags(DETACHED_PROCESS);
        }

        match cmd.spawn() {
            Ok(child) => {
                self.processes.push(child);
                print_color("[OK] Process launched in background", Colors::GREEN, true);
                print_color(
                    "[*] Discord should now detect the game (if Discord is running)",
                    Colors::CYAN,
                    false,
                );
                print_color(
                    "[!] IMPORTANT: Discord MUST be running for the spoofing to work",
                    Colors::YELLOW,
                    false,
                );
                print_color(
                    "[*] Wait a few seconds for Discord to scan processes",
                    Colors::GRAY,
                    false,
                );
                print_color(
                    "[*] TIP: You can run this tool multiple times to emulate multiple games!",
                    Colors::MAGENTA,
                    false,
                );
                true
            }
            Err(e) => {
                print_color(
                    &format!("[!] Failed to auto-launch: {e}"),
                    Colors::YELLOW,
                    false,
                );
                print_color(
                    &format!("[*] You can manually run: {}", exe_path.display()),
                    Colors::CYAN,
                    false,
                );
                false
            }
        }
    }

    /// Clean up all launched processes and created files if `AUTO_DELETE` is enabled.
    pub fn cleanup(&mut self) {
        if !config::get().auto_delete {
            return;
        }

        print_color(
            "\n[*] AUTO_DELETE enabled. Cleaning up faked processes and files...",
            Colors::CYAN,
            false,
        );

        // 1. Terminate launched processes
        for proc in &mut self.processes {
            let _ = proc.kill();
        }
        if !self.processes.is_empty() {
            thread::sleep(Duration::from_secs(1));
            for proc in &mut self.processes {
                let _ = proc.wait();
            }
        }

        // 2. Delete created files (with retries for Windows file locks)
        for file_path in &self.created_files {
            let mut deleted = false;
            for _ in 0..5 {
                if !file_path.exists() {
                    deleted = true;
                    break;
                }
                if fs::remove_file(file_path).is_ok() {
                    deleted = true;
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
            if !deleted && file_path.exists() {
                print_color(
                    &format!(
                        "[!] Failed to delete: {} (file is locked)",
                        file_path.display()
                    ),
                    Colors::YELLOW,
                    false,
                );
            }
        }

        // 3. Remove empty parent directories (deepest first)
        self.created_dirs
            .sort_by_key(|p| std::cmp::Reverse(p.components().count()));
        for dir_path in &self.created_dirs {
            if dir_path.exists() {
                let is_empty = fs::read_dir(dir_path)
                    .map(|mut it| it.next().is_none())
                    .unwrap_or(false);
                if is_empty {
                    let _ = fs::remove_dir(dir_path);
                }
            }
        }

        print_color("[OK] Cleanup complete!", Colors::GREEN, false);
    }
}

impl Default for GameFaker {
    fn default() -> Self {
        Self::new()
    }
}

/// Manual mode – user types an exact process name to fake.
pub fn manual_mode(faker: &mut GameFaker) {
    print_boxed_title("MANUAL MODE", 50, Colors::CYAN);
    print_color(
        "[*] Enter the exact process name Discord expects",
        Colors::CYAN,
        false,
    );
    print_color("[*] Examples:", Colors::GRAY, false);
    print_color("    • TslGame.exe (PUBG)", Colors::GRAY, false);
    print_color("    • League of Legends.exe (LoL)", Colors::GRAY, false);
    print_color("    • Overwatch.exe", Colors::GRAY, false);
    print_color(
        "[*] Make sure the name matches exactly (case-sensitive on some systems)",
        Colors::GRAY,
        false,
    );
    println!();

    let exe_name = prompt_line(&format!(
        "{}Executable name{} (or 'back'): ",
        Colors::BOLD,
        Colors::RESET
    ));
    if exe_name.is_empty() || matches!(exe_name.to_lowercase().as_str(), "back" | "b") {
        return;
    }

    let summary_path = faker
        .chosen_path
        .join(&config::get().fake_exe_dir)
        .join(&exe_name);
    println!("\n{}Summary:{}", Colors::BOLD, Colors::RESET);
    println!("  Executable: {}{exe_name}{}", Colors::CYAN, Colors::RESET);
    println!(
        "  Path: {}{}{}",
        Colors::GRAY,
        summary_path.display(),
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
        print_color("\n[OK] Setup complete!", Colors::GREEN, true);
        print_color(
            "[!] IMPORTANT: Discord MUST be running for the spoofing to work",
            Colors::YELLOW,
            false,
        );
    }

    wait_for_enter("\nPress Enter to continue...");
}
