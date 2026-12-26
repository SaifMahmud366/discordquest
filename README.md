\# DiscordQuest (Rust)



Standalone native Rust port of \*\*orbshacker\*\* — a game process spoofer for Discord Quests. Compiles to a single self-contained executable with no Python or external runtime required.



\## Project Structure



```text

DiscordQuest/

├── .github/workflows/release.yml   # Auto-build \& release Windows .exe

├── Cargo.toml

├── settings.example.json

└── src/

&#x20;   ├── main.rs         # Entry point (timer-mode vs main menu)

&#x20;   ├── lib.rs          # Crate root

&#x20;   ├── config.rs       # Baked trailer config, settings.json, defaults

&#x20;   ├── discord\_db.rs   # Discord Official API + GitHub backup \& search

&#x20;   ├── errors.rs       # Typed error enum

&#x20;   ├── faker.rs        # Self-copying exe, config baking, detached launch, cleanup

&#x20;   ├── net.rs          # Blocking HTTP/JSON helper (rustls)

&#x20;   ├── path\_utils.rs   # Windows-safe filename/path sanitization

&#x20;   ├── steam.rs        # Steam registry, SteamCMD API, appmanifest generator

&#x20;   ├── timer.rs        # Countdown timer \& optional self-destruction

&#x20;   ├── ui.rs           # ANSI colors, banner, spinner, prompts, menus

&#x20;   └── updater.rs      # GitHub Releases auto-updater (semver)

```



\## Build \& Run



```bash

cargo build --release

```



On Windows, the single standalone executable is generated at:



```text

target\\release\\discord\_quest.exe

```



\## Run Tests



```bash

cargo test

```



\## Configuration



On first launch, `settings.json` is automatically created next to the executable (see `settings.example.json`):



\- `CHOSEN\_FOLDER`: Destination directory for faked executables (default: `Desktop`)

\- `AUTO\_DELETE`: Automatically clean up faked files/processes on exit or timer completion (default: `false`)

\- `TIMER\_MINUTES`: Countdown duration in minutes (default: `15`)

\- `FAKE\_EXE\_DIR`: Subdirectory under `CHOSEN\_FOLDER` (default: `Win64`)

