# DiscordQuest (Rust)

Standalone native Rust port of **orbshacker**, a game process spoofer for Discord Quests. It compiles to a single self-contained executable with no Python or external runtime required.

## Project Structure

```text
DiscordQuest/
├── .github/workflows/release.yml   # Auto-build and release Windows .exe
├── Cargo.toml
├── settings.example.json
└── src/
    ├── main.rs         # Entry point (timer mode vs. main menu)
    ├── lib.rs          # Crate root
    ├── config.rs       # Baked trailer config, settings.json, defaults
    ├── discord_db.rs   # Discord Official API, GitHub backup, and search
    ├── errors.rs       # Typed error enum
    ├── faker.rs        # Self-copying exe, config baking, launch, and cleanup
    ├── net.rs          # Blocking HTTP/JSON helper (rustls)
    ├── path_utils.rs   # Windows-safe filename/path sanitization
    ├── steam.rs        # Steam registry, SteamCMD API, appmanifest generator
    ├── timer.rs        # Countdown timer and optional self-destruction
    ├── ui.rs           # ANSI colors, banner, spinner, prompts, and menus
    └── updater.rs      # GitHub Releases auto-updater (semver)
```

## Build and Run

```bash
cargo build --release
```

On Windows, the standalone executable is generated at:

```text
target\release\discord_quest.exe
```

## Run Tests

```bash
cargo test
```

## Configuration

On first launch, `settings.json` is automatically created next to the executable (see `settings.example.json`):

- `CHOSEN_FOLDER`: Destination directory for faked executables (default: `Desktop`)
- `AUTO_DELETE`: Automatically clean up faked files/processes on exit or timer completion (default: `false`)
- `TIMER_MINUTES`: Countdown duration in minutes (default: `15`)
- `FAKE_EXE_DIR`: Subdirectory under `CHOSEN_FOLDER` (default: `Win64`)
