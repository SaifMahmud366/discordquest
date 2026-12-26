//! DiscordQuest entry point.
//!
//! When renamed to a game executable or invoked with `--timer-mode [minutes]`,
//! it runs the countdown timer instead of the interactive main menu.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use discord_quest::config;
use discord_quest::discord_db::{database_mode, DiscordGamesDB};
use discord_quest::faker::{manual_mode, GameFaker};
use discord_quest::steam::steam_quest_mode;
use discord_quest::timer::run_timer;
use discord_quest::ui::{
    clear_screen, print_banner, print_color, print_menu, prompt_line, show_credits, Colors,
};
use discord_quest::updater::auto_update;

fn parse_timer_minutes(args: &[String]) -> u64 {
    if let Some(pos) = args.iter().position(|a| a == "--timer-mode") {
        if let Some(val) = args.get(pos + 1).and_then(|s| s.parse::<u64>().ok()) {
            return val;
        }
    }
    config::get().timer_minutes
}

fn run_main_menu() {
    auto_update();

    print_banner();
    print_color("Initializing DiscordQuest...", Colors::CYAN, false);
    print_color("[*] Connecting to Discord API...", Colors::GRAY, false);

    let db = match DiscordGamesDB::load() {
        Ok(db) => db,
        Err(e) => {
            print_color(&format!("[ERROR] {e}"), Colors::RED, true);
            std::process::exit(1);
        }
    };

    let mut faker = GameFaker::new();
    print_color("[OK] Ready to fake some games!", Colors::GREEN, false);
    thread::sleep(Duration::from_millis(500));

    let interrupted = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&interrupted);
    let _ = ctrlc::set_handler(move || {
        flag.store(true, Ordering::SeqCst);
    });

    while !interrupted.load(Ordering::SeqCst) {
        clear_screen();
        print_banner();

        if let Some(ref source) = db.source {
            print_color(
                &format!("   Active Database: {source} ({} games)", db.games.len()),
                Colors::GRAY,
                false,
            );
        }

        print_menu();
        let choice = prompt_line(&format!(
            "{}Select option{} [1-5]: ",
            Colors::BOLD,
            Colors::RESET
        ));

        if interrupted.load(Ordering::SeqCst) {
            print_color("\n\n[!] Interrupted by user", Colors::YELLOW, false);
            print_color("[*] Thanks for using DiscordQuest!\n", Colors::CYAN, false);
            break;
        }

        match choice.as_str() {
            "1" => database_mode(&db, &mut faker),
            "2" => manual_mode(&mut faker),
            "3" => steam_quest_mode(&mut faker),
            "4" => show_credits(),
            "5" => {
                print_color("\n[*] Thanks for using DiscordQuest!", Colors::CYAN, true);
                print_color(
                    &format!("[*] Developed by {}", config::DEVELOPER),
                    Colors::GRAY,
                    false,
                );
                print_color("\n[*] May your orbs be plentiful!", Colors::MAGENTA, false);
                break;
            }
            _ => {
                print_color(
                    "\n[ERROR] Invalid option - try 1, 2, 3, 4 or 5",
                    Colors::RED,
                    false,
                );
                thread::sleep(Duration::from_secs_f64(config::SLEEP_SHORT_SECS));
            }
        }
    }

    faker.cleanup();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if config::is_faked_game() || args.iter().any(|a| a == "--timer-mode") {
        let minutes = parse_timer_minutes(&args);
        run_timer(minutes);
    } else {
        run_main_menu();
    }
}
