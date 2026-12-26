//! Fake game process timer.
//!
//! When DiscordQuest copies itself and renames the copy to a game's executable
//! name, the copy runs this countdown timer so Discord sees the process name
//! and tracks quest progress. If `AUTO_DELETE` is enabled in the baked config
//! or `settings.json`, the process schedules cleanup of itself on completion.

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::config;
use crate::ui::Colors;

/// Run the countdown timer for `minutes` minutes.
pub fn run_timer(minutes: u64) {
    let mut remaining = minutes.saturating_mul(60);
    let mut stdout = io::stdout();

    println!(
        "{}=== DiscordQuest Timer ==={}",
        Colors::CYAN,
        Colors::RESET
    );
    println!(
        "Running for {minutes:02}:00... (keep this process alive until the quest completes)\n"
    );

    loop {
        let m = remaining / 60;
        let s = remaining % 60;
        let _ = write!(stdout, "\r  {m:02}:{s:02}  [Running]   ");
        let _ = stdout.flush();

        if remaining == 0 {
            break;
        }
        remaining -= 1;
        thread::sleep(Duration::from_secs(1));
    }

    println!("\r  {}00:00  [Complete]{}   ", Colors::RED, Colors::RESET);

    if config::get().auto_delete {
        trigger_self_destruction();
    }
}

/// Spawn a detached shell command to delete the faked executable, optional
/// `settings.json`, optional Steam manifest, and empty parent directory.
pub fn trigger_self_destruction() {
    let Ok(exe_path) = std::env::current_exe() else {
        return;
    };
    let dir_path = exe_path.parent().map(PathBuf::from);
    let settings_path = dir_path.as_ref().map(|d| d.join("settings.json"));

    let mut files_to_delete = vec![exe_path.clone()];
    if let Some(sp) = settings_path {
        if sp.exists() {
            files_to_delete.push(sp);
        }
    }
    if let Some(ref manifest) = config::get().steam_manifest_path {
        files_to_delete.push(manifest.clone());
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let files_q = files_to_delete
            .iter()
            .map(|p| format!("\"{}\"", p.to_string_lossy().replace('/', "\\")))
            .collect::<Vec<_>>()
            .join(" ");

        let mut parts = vec![
            "ping 127.0.0.1 -n 3 > nul".to_string(),
            format!("del /f /q {files_q}"),
        ];
        if let Some(dir) = dir_path {
            parts.push(format!(
                "rmdir \"{}\"",
                dir.to_string_lossy().replace('/', "\\")
            ));
        }

        let cmd_str = parts.join(" && ");
        let _ = Command::new("cmd")
            .args(["/C", &cmd_str])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    #[cfg(not(windows))]
    {
        let files_q = files_to_delete
            .iter()
            .map(|p| format!("'{}'", p.to_string_lossy().replace('\'', "'\\''")))
            .collect::<Vec<_>>()
            .join(" ");
        let mut cmd_str = format!("sleep 2 && rm -f {files_q}");
        if let Some(dir) = dir_path {
            let dir_q = format!("'{}'", dir.to_string_lossy().replace('\'', "'\\''"));
            cmd_str.push_str(&format!(" && rmdir {dir_q} 2>/dev/null || true"));
        }
        let _ = Command::new("sh")
            .args(["-c", &cmd_str])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    std::process::exit(0);
}
