# Discord Quest Completer

A small desktop helper (Tauri 2 + Vue 3 + TypeScript + Rust) that lets Discord detect a game you are "playing" so you can finish **Play a game** style Discord quests on your own schedule.

This repository is a maintained fork of [markterence/discord-quest-completer](https://github.com/markterence/discord-quest-completer). It keeps the original UI style, upgrades the stack and fixes the parts that broke as Discord changed its game detection.

> **Disclaimer**: This tool is intended for educational purposes and personal use. Please respect Discord's Terms of Service and game publishers' rights when using this application. The creators and maintainers are not liable for any damages, account suspensions, or other consequences that may arise from using this software. Use at your own risk. This project is not affiliated with, endorsed by, or connected to Discord in any way.

---

## What's new in this fork (v26.12.28)

- **Fresh game list**
  - The bundled list (`public/gamelist.json`) was regenerated from Discord's detectable-applications API (25,000+ games, trimmed from ~12 MB to ~3 MB by keeping only the fields the app uses).
  - In the app, **Refresh list** tries the Discord API first, then the GitHub Pages mirror, and keeps the working list if both fail.
  - `pnpm gamelist:update` regenerates the bundled list locally.
- **Faster search for the 25k game list**
  - Pre-built search index with diacritic/punctuation-insensitive matching (`spiderman` finds *Spider-Man*, `pokemon` finds *Pokémon™*).
  - Ranked results (exact, prefix, alias, substring, executable name), `Enter` to add the top hit, `/` or `Ctrl+K` to focus search, `Esc` to close.
- **Manual executable configuration**
  - No Windows executable registered for a game, or Discord isn't detecting it? Add your own relative executable path (for example `Binaries/Win64/Game.exe` or `Game.exe`) and optionally a display label.
  - Saved per app ID in `config.json`, can be edited or deleted at any time.
  - Paths are validated on both sides (no absolute paths, `..`, reserved Windows names or invalid characters).
- **Steam library mode (opt-in)**
  - For quests whose game is only handled by Discord through Steam files, you can create a *dummy* Steam entry in a chosen Steam library:
    - an `appmanifest_<SteamAppID>.acf` file containing a `DQCDummy` marker, and
    - a copy of the dummy runner at `steamapps/common/<InstallFolder>/<executable>`.
  - **Safety first**:
    - Never overwrites an existing `appmanifest_<SteamAppID>.acf` or an existing folder in `steamapps/common`.
    - Refuses duplicate Steam AppIDs or duplicate entries for a game.
    - Every created file is recorded in the app config.
    - **Remove Steam entry** deletes only the dummy executable and the `appmanifest` that still contains the `DQCDummy` marker; empty folders are cleaned up, anything else is left untouched and reported.
  - Steam libraries are auto-detected from the Windows registry (`HKCU\Software\Valve\Steam\SteamPath`) and `libraryfolders.vdf`, with a manual `steamapps` path fallback.
- **Reliable process management**
  - Dummy runners are tracked by PID (keyed per game + executable) instead of killing every process with the same file name.
  - Stopping uses `taskkill /F /T /PID` on Windows and process groups on Unix.
  - A `game-process-exited` event clears the UI state when a dummy is closed from its own window/tray.
- **Cleaner codebase**
  - Rust backend split into focused modules (`gamelist`, `executable`, `config`, `steam`, `process`, `runner`, `rpc`).
  - `HomeView.vue` split into `SelectedGamesList`, `GameActionsPanel`, `GameExecutables`, `ExecutableDialog`, `SteamDialog`, `BaseDialog`, `ConfirmDialog`, `StatusBadge` and `ToastHost`.
  - Deprecated `reqwest 0.11`, `once_cell`, `tauri-plugin-dialog`, `fuse.js` and other unused pieces removed; dependencies updated (Vite 8, Vue 3.5, Tailwind CSS 4, Tauri 2.13, TypeScript 6, Vitest 5).
- **Better UX**
  - Status badges (Running, Steam, Manual, No executable), toasts, busy states, keyboard shortcuts and a compact status line showing the active list source and game count.
  - Dark/light theme toggle is remembered between launches.
  - Logs (capped) and a Playground page for testing the experimental Discord RPC feature.

---

## Download / install

Ready-to-use Windows builds are produced by GitHub Actions:

1. Open the **Actions** tab of the fork.
2. Run **Release Build** (optionally with *Create a draft GitHub release* enabled).
3. Download the `tauri-win-release` artifact, or the packaged `discord-quest-completer-win32-x64-<date>.zip` from the draft release.

The zip contains:

```
discord-quest-completer.exe   the app
data/src-win.exe              dummy runner copied for every game/executable
resources/                    app resources
```

Extract the whole folder and run `discord-quest-completer.exe`. Windows 10/11 with the WebView2 runtime is required (pre-installed on current Windows).

---

## How to use

1. **Find a game**: type its name in the search bar and click **Add game**. The verified badge means the game is in Discord's detectable list.
2. **Select it** in *Selected games*.
3. **Pick an executable** under *Game Actions*:
   - Discord-registered executables for your platform are listed with a **Play** button.
   - If nothing suitable is listed, click **Add executable** and enter the relative path of the game's `.exe` (for example `Game.exe` or `Binaries/Win64/Game.exe`). A display label is optional.
   - If Discord only recognises the game through Steam files, click **Configure Steam library…** and fill in the Steam AppID, the install folder name and the executable name (see below).
4. Click **Play**. The app copies the platform dummy runner under `games/<app_id>/...` (or uses the Steam folder for Steam entries) and starts it with the game's title.
5. Open Discord → **Settings → Activity Privacy** / your profile and check that the game appears as playing. Leave the dummy running until the quest is complete.
6. Click **Stop** (or close the dummy window/tray icon) when you are done.
7. Click **Remove** next to a selected game to tidy the list (stop running dummies first). You can remove manual executables and Steam entries from the same panel.

### Where files are stored

| What | Location |
| --- | --- |
| App config (manual executables, Steam entries) | `%APPDATA%\me.markterence.discordquestcompleter\config.json` |
| Dummy executables for normal/manual mode | `<folder containing discord-quest-completer.exe>\games\<app_id>\<relative exe path>` |
| Steam dummy manifest | `<steamapps>\appmanifest_<SteamAppID>.acf` |
| Steam dummy executable | `<steamapps>\common\<InstallFolder>\<executable name>` |

If `config.json` is corrupted, the app keeps a copy as `config.json.bak` and starts with an empty config.

### Steam library mode in detail

Discord detects many Steam games by reading `steamapps/appmanifest_<appid>.acf` and checking for the game's executable inside `steamapps/common/<installdir>`. Steam mode recreates that layout with a dummy executable:

- **Steam AppID**: the numeric ID from the game's Steam store page URL (`store.steampowered.com/app/<SteamAppID>/...`) or SteamDB.
- **Install folder**: the `installdir` Steam uses for the game (usually the game name without trademark symbols, e.g. `Shift At Midnight`). It must not already exist in `common`.
- **Executable name**: relative path of the executable Discord expects (may include sub-folders, e.g. `Game/Binaries/Win64/Game.exe`). The app suggests a value based on the game name and the Windows executable from Discord's list; adjust it if needed.

Safety behaviour:

- If `appmanifest_<SteamAppID>.acf` or `common/<InstallFolder>` already exists, creation is refused and nothing is touched. This protects real installations.
- The generated manifest contains `"DQCDummy" "1"`. Cleanup refuses to delete a manifest that no longer contains this marker (for example if Steam replaced it with a real one).
- Only the dummy executable and empty folders are removed on cleanup. If other files are inside the folder they are left untouched and a warning is shown.
- Steam itself may show the dummy entry as an installed app while it exists — remove the Steam entry once you no longer need it.

> Steam auto-detection and the Windows runner are Windows-focused. On Linux/macOS the Steam dialog falls back to a manual `steamapps` path and `.app` bundles are not supported in Steam mode.

---

## Development

### Prerequisites

- Node.js **22.12+** (CI uses Node 24) and pnpm **12** (`corepack enable` or `npm i -g pnpm@12`)
- Rust **stable** with the platform C/C++ toolchain (MSVC Build Tools on Windows)
- Tauri CLI is installed as a dev dependency

### Commands

```bash
pnpm install

# Frontend only (browser, mocked Tauri APIs are not available for launching)
pnpm dev

# Full desktop app
pnpm tauri dev

# Type-check + production frontend build
pnpm build

# Unit tests (Vitest)
pnpm test

# Refresh the bundled game list (Discord API -> mirror fallback)
pnpm gamelist:update

# Build the Windows runner and copy it into src-tauri/resources
pnpm build:runner:win
pnpm copy:runner:win
# (or a single command)
pnpm sync:runner
```

`pnpm build` writes the frontend to `dist/`, which Tauri embeds. `src-tauri/resources/src-win.exe` must exist before `pnpm tauri build`; the helper scripts above (or CI) create it.

### CI / builds

- **`.github/workflows/ci.yml`** — runs on pushes/PRs to `main`:
  - frontend job: `pnpm install --frozen-lockfile`, `pnpm test`, `pnpm build`;
  - rust job (Windows): builds the runner, runs `cargo test --lib` for the Tauri crate and uploads the resolved `Cargo.lock`.
- **`.github/workflows/build-release.yaml`** — `workflow_dispatch` only; builds the Windows release bundle with `tauri-action`, uploads `tauri-win-release`, and optionally creates a draft GitHub release with a date-based tag.

There is no GitHub Pages mirror in this fork; live refreshes fall back to the upstream mirror (`markterence.github.io`) if the Discord API is unavailable.

### Project layout

```
src/                        Vue 3 frontend (TypeScript, Tailwind CSS 4)
  components/               dialogs, lists, actionable panels, badges, toasts
  composables/              global state, game library, user config, processes, RPC
  lib/                      pure helpers: search index, executable utils, gamelist parsing (+ tests)
  pages/                    HomeView, Playground
  types/                    shared TypeScript types
public/gamelist.json        bundled game list (trimmed, generated by scripts/update-gamelist.mjs)
scripts/update-gamelist.mjs refreshes the bundled game list
src-tauri/                  Tauri 2 Rust backend
  src/gamelist.rs           fetch + trim Discord detectable list
  src/executable.rs         path validation, dummy runner copies
  src/config.rs             config.json persistence for manual executables & Steam entries
  src/steam.rs              Steam library detection, ACF generation, safe create/cleanup
  src/process.rs            PID-tracked launching/stopping and exit events
  src/runner.rs, rpc.rs     experimental Discord RPC (discord-sdk)
src-win/                    tiny native Windows dummy window/tray runner (C++ via cc)
src-darwin/, src-linux/     macOS/Linux dummy runners
```

### Tests

- `src/lib/*.test.ts` — search normalisation/ranking, executable collection rules, gamelist parsing (Vitest).
- `src-tauri/src/*.rs` — `#[cfg(test)]` modules for path validation, config handling, ACF/VDF/registry parsing, Steam AppID validation and gamelist parsing (`cargo test`).

---

## Credits & license

- Original project: [markterence/discord-quest-completer](https://github.com/markterence/discord-quest-completer) (MIT).
- Fork maintenance and updates: [Tk0huynh](https://github.com/Tk0huynh).
- Built with [Tauri](https://tauri.app), [Vue](https://vuejs.org), [Tailwind CSS](https://tailwindcss.com), [Vite](https://vite.dev) and [discord-sdk](https://github.com/discord/rust-sdk).

Licensed under the MIT License — see [LICENSE](LICENSE).
