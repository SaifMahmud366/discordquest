//! Path and filename sanitization for Windows compatibility.

use once_cell::sync::Lazy;
use regex::Regex;

/// Illegal characters for Windows paths:
/// `< > : " / \ | ? *`, ASCII control characters (0–31), and `™ ® © ℠ ℗`.
static ILLEGAL_CHARS_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"[\x00-\x1f<>:"/\\|?*™®©℠℗]"#).expect("valid illegal chars regex")
});

static TRAILING_DOTS_SPACES_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"[\s.]+$").expect("valid trailing dots/spaces regex"));

static DRIVE_PREFIX_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[a-zA-Z]:[/\\]*").expect("valid drive prefix regex"));

/// Windows reserved device names.
const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Sanitize a single filename for Windows compatibility.
pub fn sanitize_filename(name: &str, replacement: &str) -> String {
    if name.is_empty() {
        return "unnamed".to_string();
    }

    let cleaned = ILLEGAL_CHARS_RE.replace_all(name, replacement);
    let cleaned = TRAILING_DOTS_SPACES_RE.replace(cleaned.trim(), "");

    if cleaned.is_empty() {
        return "unnamed".to_string();
    }

    let stem = cleaned.split('.').next().unwrap_or("").to_uppercase();
    if RESERVED_NAMES.contains(&stem.as_str()) {
        format!("_{cleaned}")
    } else {
        cleaned.into_owned()
    }
}

/// Sanitize a single path segment (folder name).
pub fn sanitize_path_segment(segment: &str, replacement: &str) -> String {
    sanitize_filename(segment, replacement)
}

/// Sanitize a relative path (e.g., `Bin/Win64/Game.exe`), stripping drive letters
/// and parent-directory traversal segments.
pub fn sanitize_relative_path(path_str: &str, replacement: &str) -> String {
    if path_str.is_empty() {
        return "unnamed".to_string();
    }

    let normalized = path_str.replace('\\', "/");
    let normalized = DRIVE_PREFIX_RE.replace(&normalized, "");

    let mut cleaned_segments = Vec::new();
    for seg in normalized.split('/') {
        let seg = seg.trim();
        if seg.is_empty() || seg == "." || seg == ".." {
            continue;
        }
        let clean_seg = sanitize_filename(seg, replacement);
        if !clean_seg.is_empty() {
            cleaned_segments.push(clean_seg);
        }
    }

    if cleaned_segments.is_empty() {
        "unnamed".to_string()
    } else {
        cleaned_segments.join("/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_filename_illegal_and_trademarks() {
        assert_eq!(sanitize_filename("Game™: The <Best>?", ""), "Game The Best");
        assert_eq!(sanitize_filename("", ""), "unnamed");
        assert_eq!(sanitize_filename("   ...", ""), "unnamed");
        assert_eq!(sanitize_filename("CON", ""), "_CON");
        assert_eq!(sanitize_filename("nul.txt", ""), "_nul.txt");
        assert_eq!(sanitize_filename("Game.exe.", ""), "Game.exe");
    }

    #[test]
    fn test_sanitize_relative_path() {
        assert_eq!(
            sanitize_relative_path(r"C:\Games\..\Bin\./Game.exe", ""),
            "Games/Bin/Game.exe"
        );
        assert_eq!(sanitize_relative_path("", ""), "unnamed");
        assert_eq!(sanitize_relative_path("../../", ""), "unnamed");
        assert_eq!(
            sanitize_relative_path("Win64\\TslGame.exe", ""),
            "Win64/TslGame.exe"
        );
    }
}
