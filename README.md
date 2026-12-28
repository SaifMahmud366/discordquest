<div align="center">

# 🎮 DiscordQuest

**A standalone game process spoofer for Discord Quests, written in Rust.**

[![Rust](https://img.shields.io/badge/Rust-2021%20Edition-orange?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows-blue?style=for-the-badge&logo=windows)](https://www.microsoft.com/windows)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg?style=for-the-badge)](LICENSE.txt)
[![Version](https://img.shields.io/badge/Version-1.0.0-green?style=for-the-badge)](https://github.com/SaifMahmud366/discordquest/releases)
[![GitHub Release](https://img.shields.io/github/v/release/SaifMahmud366/discordquest?style=for-the-badge&logo=github)](https://github.com/SaifMahmud366/discordquest/releases/latest)
[![GitHub Downloads](https://img.shields.io/github/downloads/SaifMahmud366/discordquest/total?style=for-the-badge&logo=github)](https://github.com/SaifMahmud366/discordquest/releases)
[![GitHub Stars](https://img.shields.io/github/stars/SaifMahmud366/discordquest?style=for-the-badge&logo=github)](https://github.com/SaifMahmud366/discordquest/stargazers)

</div>

---

> [!WARNING]
> **EDUCATIONAL PURPOSES ONLY** — Please read the [Disclaimer](#-disclaimer) before using this project.

## 📖 About

**DiscordQuest** is a lightweight, standalone CLI tool that demonstrates how Discord's game detection works. Discord detects games by scanning the names of running processes and matching them against its detectable-applications database. This tool copies itself under the exact executable name Discord expects for a game, launches that copy as a countdown timer process, and Discord's process scan picks it up.

It was built as a learning project to explore:

- 🦀 Rust CLI application structure (modules, error handling, testing)
- 🌐 Working with public HTTP APIs (Discord, Steam, GitHub)
- 🪟 Windows-specific behaviour (registry lookup, executable copying)
- 📦 Self-updating binaries and embedded configuration

## 🧠 How It Works

Discord does not check whether a real game is actually rendering anything. It periodically scans the list of running processes on your PC and compares the process names against its database of detectable games. If a running process name matches the executable name registered for a game, Discord marks you as playing that game. DiscordQuest is built entirely around that one mechanism:

![DiscordQuest Architecture](docs/architecture.svg)

### Step by step

1. **Startup & auto-update** — On launch, the tool checks the latest GitHub Release and compares its tag against the built-in version using semantic versioning. If a newer version exists, it downloads the new `.exe`, verifies it with SHA-256, and replaces itself.
2. **Loading the games database** — It fetches Discord's official detectable-games list from `https://discord.com/api/v9/applications/detectable`. Each entry contains the game's name, aliases, and the executable names Discord looks for on each OS. If the Discord API is unreachable, it automatically falls back to a backup copy of the database hosted on GitHub.
3. **Choosing a game** — Depending on the mode:
   - **Database Search:** you search by name or abbreviation (e.g. `PUBG`, `League`, `Valorant`). The tool matches against game names and aliases, then picks the Windows executable, automatically skipping launchers, crash reporters, anti-cheat helpers, and installers (`launcher`, `crash`, `_eac.exe`, `setup`, etc.).
   - **Manual Mode:** you type the exact process name yourself (e.g. `TslGame.exe`, `Overwatch.exe`).
   - **Steam Quest Mode:** see below.
4. **Copying itself** — The tool copies its own executable to `Desktop/Win64/` (configurable) and renames the copy to the game's executable name. It also appends your settings as JSON to the end of the copied binary, so the copy carries its own configuration and needs no extra files.
5. **Timer mode** — When the copy starts, it sees that its own filename is no longer `discord_quest`, so instead of showing the menu it runs a countdown timer (15 minutes by default). This keeps a process with the game's name alive, which is exactly what Discord's scanner needs to see.
6. **Detection** — Discord scans running processes, finds the matching name, and registers you as playing the game. The process must stay running for the full timer for quest progress to keep counting.
7. **Cleanup** — When the timer ends, if `AUTO_DELETE` is enabled, the copy deletes itself, any generated Steam manifest, and the empty folders it created. Otherwise the files stay where they were created.

> **IMPORTANT:** Discord **must** be running for detection to work.

### How Steam Quest Mode works

Some games require Discord to verify that Steam has at least partially downloaded them, so a matching process name alone is not enough. For those, Steam Quest Mode additionally:

1. Locates your Steam installation from the Windows registry (`HKCU\Software\Valve\Steam`), falling back to the default install path or asking you to enter it manually
2. Searches the Steam Store by game name so you can pick the exact app (demos and DLCs are separate entries)
3. Fetches the app's install folder and launch executable from the SteamCMD public API
4. Generates an `appmanifest_<appid>.acf` file in your `steamapps/` folder, which is the file Steam itself creates for an installed game
5. Places the renamed copy inside `steamapps/common/<installdir>/` at the same relative path the real game executable would use, and launches it in timer mode

Discord then sees a valid Steam manifest plus a running process with the expected name and path.

## ✨ Features

- **🔍 Database Search Mode** — Search thousands of games by name or abbreviation using Discord's official detectable-games API, with an automatic backup database if the API is unavailable
- **✏️ Manual Mode** — Type any exact process name yourself
- **🎯 Steam Quest Mode** — Generates a Steam `appmanifest` + process for games that verify a Steam installation
- **⏱️ Built-in Timer** — The copied process runs a visible countdown (15 minutes by default)
- **🔄 Auto-Updater** — Checks GitHub Releases on startup and verifies downloads with SHA-256
- **🧹 Optional Auto-Delete** — Cleans up created files, folders, and Steam manifests when the timer finishes
- **🎮 Multi-Game Emulation** — Run the tool multiple times to emulate several games at once
- **🪶 Tiny & Fast** — Single standalone `.exe`, size-optimized release profile (`opt-level = "z"`, LTO, stripped), no installer, no runtime dependencies

## 🚀 Usage

### Option 1: Download a Release

1. Download the latest `.exe` from the [Releases page](https://github.com/SaifMahmud366/discordquest/releases/latest)
2. Make sure Discord is running
3. Run the executable and pick a mode from the main menu
4. Search for a game, select it, and keep the timer process running until it completes

### Option 2: Build from Source

**Requirements:** [Rust](https://rustup.rs/) (2021 edition) on Windows

```bash
git clone https://github.com/SaifMahmud366/discordquest.git
cd discordquest
cargo build --release
```

The binary will be at `target/release/discord_quest.exe`.

Run the test suite with:

```bash
cargo test
```

### Timer Mode (Advanced)

The binary doubles as its own timer process. When renamed to a game executable, or invoked directly, it runs the countdown instead of the menu:

```bash
discord_quest.exe --timer-mode 15
```

## ⚙️ Configuration

On first run, a `settings.json` file is created next to the executable:

```json
{
  "CHOSEN_FOLDER": "C:/Users/YourName/Desktop",
  "AUTO_DELETE": false,
  "TIMER_MINUTES": 15,
  "FAKE_EXE_DIR": "Win64"
}
```

| Setting | Default | Description |
| :--- | :--- | :--- |
| `CHOSEN_FOLDER` | Your Desktop | Base folder where fake game folders are created |
| `AUTO_DELETE` | `false` | Delete created files/folders automatically when the timer ends |
| `TIMER_MINUTES` | `15` | How long the fake process stays alive |
| `FAKE_EXE_DIR` | `Win64` | Subfolder name created inside `CHOSEN_FOLDER` |
| `STEAM_MANIFEST_PATH` | *(auto)* | Path of the generated Steam manifest, used for cleanup |

Settings are resolved in this order: config baked into a copied executable → `settings.json` → built-in defaults.

## 📁 Project Structure

```text
discordquest/
├── Cargo.toml            # Package metadata, dependencies, release profile
├── LICENSE.txt           # GNU GPL v3 license
├── README.md             # You are here
└── src/
    ├── main.rs           # Entry point: main menu loop / timer-mode switch
    ├── lib.rs            # Library root, module declarations
    ├── config.rs         # Settings loading, baked config, constants, endpoints
    ├── discord_db.rs     # Discord games database loading, search, Database Mode
    ├── faker.rs          # GameFaker: copies/launches the exe, Manual Mode, cleanup
    ├── steam.rs          # Steam Quest Mode: registry, Store search, appmanifest
    ├── timer.rs          # Countdown timer + optional self-cleanup
    ├── updater.rs        # GitHub Releases auto-updater with SHA-256 check
    ├── net.rs            # Shared HTTP client helpers
    ├── path_utils.rs     # Filename/path sanitization helpers
    ├── errors.rs         # Central error types (thiserror)
    └── ui.rs             # Terminal UI: banner, menu, colors
```

### Key Dependencies

| Crate | Purpose |
| :--- | :--- |
| `reqwest` | Blocking HTTP client (rustls) |
| `serde` / `serde_json` | JSON serialization for APIs and settings |
| `winreg` | Reading the Steam path from the Windows registry |
| `sha2` | Verifying downloaded updates |
| `semver` | Comparing release versions |
| `ctrlc` | Graceful Ctrl+C handling |
| `thiserror` | Ergonomic error types |
| `directories` | Locating the user's Desktop folder |

## 💡 Pro Tips

- Use **Steam Quest Mode** for games not detected by Database or Manual mode
- Find Steam AppIDs at [steamdb.info](https://steamdb.info)
- In Steam Quest Mode, demos and DLCs are listed separately — pick the right one
- The fake process must stay running for the full timer for Discord to track progress
- Run the tool multiple times to emulate multiple games simultaneously

## ⚠️ Disclaimer

> **This project is created and shared strictly for educational and research purposes only.**
>
> - It exists to demonstrate how process-name-based game detection works, and to practice Rust development, public API integration, and Windows system interaction.
> - This project is **not affiliated with, endorsed by, or connected to Discord Inc. or Valve Corporation** in any way. "Discord" and "Steam" are trademarks of their respective owners.
> - Using this tool may violate Discord's [Terms of Service](https://discord.com/terms) and/or Community Guidelines, and may result in consequences including removal of quest rewards, account restrictions, or account termination.
> - **You are solely responsible** for how you use this software and for complying with the terms of any third-party service. The developer is **not responsible** for any consequences, damages, account actions, or losses resulting from the use or misuse of this project.
> - This software is provided **"as is"**, without warranty of any kind, express or implied, as stated in the GPL-3.0 license.
> - If you do not agree with these terms, do not download, build, or use this project.
>
> **Use at your own risk.**

## 🙌 Credits

- **Rust port:** [Saif Mahmud](https://github.com/SaifMahmud366)
- **Origin:** [orbshacker](https://github.com/strykey/orbshacker)
- **Database sources:** [Discord Official API](https://discord.com/developers/docs/intro); [GitHub archive by Cynosphere](https://github.com/Cynosphere/Discord-Quest- datasets)
- **Steam data:** [SteamCMD public API](https://developer.valvesoftware.com/wiki/SteamCMD); [Steam Store search API](https://store.steampowered.com/api/)

## 📄 License

This project is licensed under the **GNU General Public License v3.0** — see the [LICENSE.txt](LICENSE.txt) file for details.

<div align="center">

*May your orbs be plentiful!* ✨

</div>
