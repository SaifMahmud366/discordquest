//! Auto-updater from GitHub Releases.
//!
//! Compares the compiled binary's `VERSION` against the latest GitHub Release tag.
//! If a newer version exists, downloads the `.exe` asset and replaces itself.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::config;
use crate::net::{build_client, fetch_json};
use crate::ui::{loading_animation, print_color, Colors};

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubRelease {
    #[serde(default)]
    pub tag_name: String,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

/// Parse a tag like `"v2.2.0"` or `"2.2.0"` into a `semver::Version`.
pub fn parse_version(tag: &str) -> Result<Version, semver::Error> {
    Version::parse(tag.trim_start_matches('v'))
}

/// Find the first `.exe` asset in a release.
pub fn find_exe_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    assets
        .iter()
        .find(|a| a.name.to_lowercase().ends_with(".exe"))
}

/// Compute the SHA-256 hex digest of a file.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn cleanup_old_exe(old_exe: &Path) {
    if old_exe.exists() {
        let _ = fs::remove_file(old_exe);
    }
}

fn get_latest_release() -> Option<GitHubRelease> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/releases/latest",
        config::GITHUB_REPO_OWNER,
        config::GITHUB_REPO_NAME
    );
    let headers = [("User-Agent", "discord_quest")];
    fetch_json::<GitHubRelease>(&url, &headers, &[], Some(config::REQUEST_TIMEOUT_SECS)).ok()
}

fn download_file(url: &str, dest: &Path) -> Result<(), String> {
    let client = build_client(config::REQUEST_TIMEOUT_LONG_SECS).map_err(|e| e.to_string())?;
    let mut resp = client
        .get(url)
        .header("User-Agent", "discord_quest")
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let mut out = File::create(dest).map_err(|e| e.to_string())?;
    io::copy(&mut resp, &mut out).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn schedule_delete(path: &Path) {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let script_path = std::env::temp_dir().join("discord_quest_cleanup.cmd");
    let content = format!(
        "@echo off\r\n\
         set \"TARGET={}\"\r\n\
         :loop\r\n\
         del /f /q \"%TARGET%\" >nul 2>&1\r\n\
         if exist \"%TARGET%\" (\r\n\
           timeout /t 1 /nobreak >nul\r\n\
           goto loop\r\n\
         )\r\n\
         del /f /q \"%~f0\" >nul 2>&1\r\n",
        path.display()
    );
    if fs::write(&script_path, content).is_ok() {
        let _ = Command::new("cmd")
            .args(["/C", &script_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    } else {
        cleanup_old_exe(path);
    }
}

#[cfg(not(windows))]
fn schedule_delete(path: &Path) {
    cleanup_old_exe(path);
}

fn replace_exe(new_exe: &Path) {
    let Ok(current_exe) = std::env::current_exe() else {
        return;
    };
    let old_exe: PathBuf = current_exe.with_extension("old");
    cleanup_old_exe(&old_exe);

    if let Err(e) = fs::rename(&current_exe, &old_exe) {
        print_color(
            &format!("[UPDATE] Failed to apply update: {e}"),
            Colors::RED,
            false,
        );
        return;
    }

    if let Err(e) = fs::rename(new_exe, &current_exe) {
        if old_exe.exists() && !current_exe.exists() {
            let _ = fs::rename(&old_exe, &current_exe);
        }
        print_color(
            &format!("[UPDATE] Failed to apply update: {e}"),
            Colors::RED,
            false,
        );
        return;
    }

    print_color("[UPDATE] Updated to new version!", Colors::GREEN, true);
    print_color("[UPDATE] Restarting...", Colors::CYAN, false);

    let _ = Command::new(&current_exe).spawn();
    schedule_delete(&old_exe);
    std::process::exit(0);
}

/// Check GitHub Releases for a newer version and auto-update if available.
pub fn auto_update() {
    // Only auto-update Windows release binaries
    if !cfg!(windows) {
        return;
    }

    if let Ok(exe) = std::env::current_exe() {
        cleanup_old_exe(&exe.with_extension("old"));
    }

    loading_animation("Checking for updates", 1.2);

    let Some(release) = get_latest_release() else {
        return;
    };

    let (Ok(remote_ver), Ok(local_ver)) = (
        parse_version(&release.tag_name),
        parse_version(config::VERSION),
    ) else {
        return;
    };

    if remote_ver <= local_ver {
        print_color(
            &format!("[UPDATE] You're up to date (v{})", config::VERSION),
            Colors::CYAN,
            false,
        );
        return;
    }

    let Some(asset) = find_exe_asset(&release.assets) else {
        print_color(
            &format!(
                "[UPDATE] {} available but no .exe found in release",
                release.tag_name
            ),
            Colors::YELLOW,
            false,
        );
        print_color(
            &format!(
                "[UPDATE] Download manually: {}/releases/latest",
                config::AppConfig::repo_url()
            ),
            Colors::GRAY,
            false,
        );
        return;
    };

    print_color(
        &format!(
            "[UPDATE] New version available: {} → {}",
            config::VERSION,
            release.tag_name
        ),
        Colors::GREEN,
        true,
    );
    loading_animation(&format!("Downloading {}", asset.name), 2.0);

    let tmp_path = std::env::temp_dir().join("discord_quest_update.exe");
    match download_file(&asset.browser_download_url, &tmp_path) {
        Ok(()) => replace_exe(&tmp_path),
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            print_color(
                &format!("[UPDATE] Download failed: {e}"),
                Colors::YELLOW,
                false,
            );
            print_color(
                &format!(
                    "[UPDATE] Download manually: {}/releases/latest",
                    config::AppConfig::repo_url()
                ),
                Colors::GRAY,
                false,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_version() {
        assert_eq!(parse_version("v2.2.0").unwrap(), Version::new(2, 2, 0));
        assert_eq!(parse_version("1.0.3").unwrap(), Version::new(1, 0, 3));
        assert!(parse_version("not-a-version").is_err());
    }

    #[test]
    fn test_find_exe_asset() {
        let assets = vec![
            ReleaseAsset {
                name: "source.tar.gz".into(),
                browser_download_url: "https://example.com/source.tar.gz".into(),
            },
            ReleaseAsset {
                name: "DiscordQuest.exe".into(),
                browser_download_url: "https://example.com/DiscordQuest.exe".into(),
            },
        ];
        assert_eq!(
            find_exe_asset(&assets).map(|a| a.name.as_str()),
            Some("DiscordQuest.exe")
        );
    }

    #[test]
    fn test_sha256_file() {
        let path = std::env::temp_dir().join("dq_sha256_test.txt");
        fs::write(&path, b"hello").unwrap();
        let hash = sha256_file(&path).unwrap();
        let _ = fs::remove_file(&path);
        assert_eq!(
            hash,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }
}
