//! Terminal UI helpers: ANSI colors, banners, animations, prompts, menus, credits.

use std::io::{self, Write};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use crate::config;

pub struct Colors;

impl Colors {
    pub const RESET: &'static str = "\x1b[0m";
    pub const BOLD: &'static str = "\x1b[1m";
    pub const RED: &'static str = "\x1b[91m";
    pub const GREEN: &'static str = "\x1b[92m";
    pub const YELLOW: &'static str = "\x1b[93m";
    pub const BLUE: &'static str = "\x1b[94m";
    pub const MAGENTA: &'static str = "\x1b[95m";
    pub const CYAN: &'static str = "\x1b[96m";
    pub const WHITE: &'static str = "\x1b[97m";
    pub const GRAY: &'static str = "\x1b[90m";
}

/// Print colored text followed by a newline.
pub fn print_color(text: &str, color: &str, bold: bool) {
    let style = if bold { Colors::BOLD } else { "" };
    println!("{style}{color}{text}{}", Colors::RESET);
}

/// Clear the terminal screen.
pub fn clear_screen() {
    if cfg!(windows) {
        let _ = Command::new("cmd").args(["/C", "cls"]).status();
    } else {
        let _ = Command::new("clear").status();
    }
}

/// Print a boxed title with ASCII borders.
pub fn print_boxed_title(title: &str, width: usize, color: &str) {
    let inner = width.saturating_sub(2);
    let border = format!(
        "{}{color}+{}+{}",
        Colors::BOLD,
        "-".repeat(inner),
        Colors::RESET
    );

    let title_len = title.chars().count().min(inner);
    let avail = inner.saturating_sub(title_len);
    let pad_left = avail / 2;
    let pad_right = avail - pad_left;

    println!("\n{border}");
    println!(
        "{bold}{color}|{reset}{left}{bold}{title}{reset}{right}{bold}{color}|{reset}",
        bold = Colors::BOLD,
        reset = Colors::RESET,
        left = " ".repeat(pad_left),
        right = " ".repeat(pad_right),
    );
    println!("{border}\n");
}

/// Display ASCII banner.
pub fn print_banner() {
    println!(
        r#"
{cyan}{bold}
  _____ _____  _____  _____ ____  _____  _____   ____  _    _ ______  _____ _______ 
 |  __ \_   _|/ ____|/ ____/ __ \|  __ \|  __ \ / __ \| |  | |  ____|/ ____|__   __|
 | |  | || | | (___ | |   | |  | | |__) | |  | | |  | | |  | | |__  | (___    | |   
 | |  | || |  \___ \| |   | |  | |  _  /| |  | | |  | | |  | |  __|  \___ \   | |   
 | |__| || |_ ____) | |___| |__| | | \ \| |__| | |__| | |__| | |____ ____) |  | |   
 |_____/_____|_____/ \_____\____/|_|  \_\_____/ \___\_\\____/|______|_____/   |_|   
                                                                                                                                                                                                                                                                                                                                                                                                                                                               
{reset}
    {gray}Developer: {cyan}{dev}{reset}
    {gray}Version: {white}{ver}{reset}
    {gray}Database: {green}Discord Official API + GitHub Archive{reset}
"#,
        cyan = Colors::CYAN,
        bold = Colors::BOLD,
        reset = Colors::RESET,
        gray = Colors::GRAY,
        white = Colors::WHITE,
        green = Colors::GREEN,
        dev = config::DEVELOPER,
        ver = config::VERSION,
    );
}

/// Display a spinner loading animation for `duration_secs`.
pub fn loading_animation(text: &str, duration_secs: f64) {
    let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    let end = Instant::now() + Duration::from_secs_f64(duration_secs);
    let mut i = 0usize;
    let mut stdout = io::stdout();

    while Instant::now() < end {
        let _ = write!(
            stdout,
            "\r{}{}{} {}",
            Colors::CYAN,
            frames[i % frames.len()],
            Colors::RESET,
            text
        );
        let _ = stdout.flush();
        thread::sleep(Duration::from_millis(100));
        i += 1;
    }

    let _ = write!(stdout, "\r{}\r", " ".repeat(text.chars().count() + 5));
    let _ = stdout.flush();
}

/// Print a prompt (without newline), flush stdout, and read a trimmed line from stdin.
pub fn prompt_line(prompt: &str) -> String {
    print!("{prompt}");
    let _ = io::stdout().flush();
    let mut buf = String::new();
    let _ = io::stdin().read_line(&mut buf);
    buf.trim().to_string()
}

/// Ask a Y/n confirmation question. Returns `true` if the user confirms (empty, `y`, or `yes`).
pub fn ask_confirm(prompt: &str) -> bool {
    let ans = prompt_line(&format!(
        "\n{}{prompt}{} [Y/n]: ",
        Colors::BOLD,
        Colors::RESET
    ))
    .to_lowercase();
    matches!(ans.as_str(), "" | "y" | "yes")
}

/// Pause until the user presses Enter.
pub fn wait_for_enter(message: &str) {
    let _ = prompt_line(&format!("{}{message}{}", Colors::GRAY, Colors::RESET));
}

/// Display the main menu.
pub fn print_menu() {
    print_boxed_title("MAIN MENU", 50, Colors::CYAN);
    println!(
        "  {}{green}1.{} Search Discord database (Official API)",
        Colors::BOLD,
        Colors::RESET,
        green = Colors::GREEN
    );
    println!(
        "  {}{green}2.{} Manual mode (custom executable)",
        Colors::BOLD,
        Colors::RESET,
        green = Colors::GREEN
    );
    println!(
        "  {}{yellow}3.{} Steam Quest Mode  {yellow}{}",
        Colors::BOLD,
        Colors::RESET,
        Colors::RESET,
        yellow = Colors::YELLOW
    );
    println!(
        "  {}{green}4.{} Credits & Info",
        Colors::BOLD,
        Colors::RESET,
        green = Colors::GREEN
    );
    println!(
        "  {}{red}5.{} Exit\n",
        Colors::BOLD,
        Colors::RESET,
        red = Colors::RED
    );
}

/// Display credits screen.
pub fn show_credits() {
    print_boxed_title("CREDITS", 65, Colors::CYAN);
    println!(
        r#"
    {bold}Developer:{reset} {cyan}{dev}{reset}
    {bold}Version:{reset}   {white}{ver}{reset}

    {bold}Description:{reset}
    This tool works as a game process spoofer. It tricks Discord into
    thinking you're running a game by creating fake processes with the
    exact names Discord expects.

    {bold}IMPORTANT:{reset} {red}Discord MUST be running for this to work!{reset}

    {bold}How it works (Game Spoofing):{reset}
    1. Connects to Discord's official API to get the latest game list
    2. Finds the exact process name Discord expects for each game
    3. Copies the executable to Desktop/Win64/ and renames it to match
    4. Launches the fake process in background
    5. Discord scans running processes and detects the fake process name
    6. Discord thinks you're playing the game (process name match)
    7. The fake process must stay running for Discord to keep detecting it

    {bold}Steam Quest Mode (NEW):{reset}
    Some games (Marathon, Toxic Commando…) require Discord to verify
    that Steam has at least partially downloaded them.
    Steam Quest Mode bypasses this by:
    1. Fetching app info automatically from SteamCMD public API
    2. Generating a fake appmanifest_<appid>.acf in your steamapps/ folder
    3. Placing the fake exe directly in steamapps/common/<installdir>/
    Discord then sees a valid Steam manifest + a running process = quest detected.

    {bold}Database Sources:{reset}
    • Primary: Discord Official API
    • Backup:  GitHub Archive by Cynosphere

    {bold}Pro Tips:{reset}
    • Use Steam Quest Mode for games not detected by modes 1 or 2
    • Find AppIDs at https://steamdb.info
    • The fake process must stay running for Discord to detect it

    {bold}{green}Multi-Game Emulation:{reset}
    • Run this tool multiple times to emulate multiple games at once
    • Complete ALL orb quests simultaneously in just 15 minutes

    {bold}{red}WARNING - EDUCATIONAL PURPOSES ONLY{reset}
    • Users are SOLELY responsible for compliance with Discord ToS
    • The developers are NOT responsible for any consequences
    • Use at your own risk

    {gray}Made by {dev}{reset}
    {gray}Press Enter to return to menu...{reset}
"#,
        bold = Colors::BOLD,
        reset = Colors::RESET,
        cyan = Colors::CYAN,
        white = Colors::WHITE,
        red = Colors::RED,
        green = Colors::GREEN,
        gray = Colors::GRAY,
        dev = config::DEVELOPER,
        ver = config::VERSION,
    );
    let mut buf = String::new();
    let _ = io::stdin().read_line(&mut buf);
}
```[cite: 1]