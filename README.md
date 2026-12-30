# Discord Quest Completer

A small desktop helper (Tauri 2 + Vue 3 + TypeScript + Rust) that lets Discord detect a game you are "playing" so you can finish **Play a game** style Discord quests on your own schedule.

This repository is a maintained fork of [markterence/discord-quest-completer](https://github.com/markterence/discord-quest-completer). It keeps the original UI style, upgrades the stack and fixes the parts that broke as Discord changed its game detection.

> **Disclaimer**: This tool is intended for educational purposes and personal use. Please respect Discord's Terms of Service and game publishers' rights when using this application. The creators and maintainers are not liable for any damages, account suspensions, or other consequences that may arise from using this software. Use at your own risk. This project is not affiliated with, endorsed by, or connected to Discord in any way.

> **Important — the official Discord desktop app is required.** Discord only credits *Play a game* quest progress from its **official desktop app** (Stable, PTB or Canary) while that app is open and logged in on the same PC. Third-party clients such as **Legcord, Vesktop, Equibop, ArmCord, Dorion, WebCord** or the browser web app may show Rich Presence, but they do **not** count toward quests. Since v26.12.30 the app detects which client is running and warns you before starting a dummy.
>
> **Account risk**: since April 2026 Discord has been sending "unusual Quest activity" warnings and temporarily restricting quests (reports of 14-day limits in November 2026) to accounts that automate quests, citing its Inauthentic Engagement policy. Use this tool only if you accept that risk.

---

## What's new in this fork (v26.12.30)

- **Official Discord client check**
  - New Rust command `detect_discord_clients` (Windows `tasklist`, Unix `ps`) recognises the official `Discord.exe` / `DiscordPTB.exe` / `DiscordCanary.exe` clients and reports known third-party clients (Legcord, Vesktop, ArmCord, Equibop, WebCord, Dorion).
  - *Game Actions* now shows an **Official Discord: Running / Not detected** box with a *Recheck* button, polled every 10 seconds and whenever the window regains focus.
  - An **Open official Discord** button (`open_official_discord` command) launches an installed official client (Stable/PTB/Canary) or opens [discord.com/download](https://discord.com/download) when it is missing. The official app can run next to Legcord/Vesktop.
  - Pressing **Play** without the official client open shows a clear warning dialog (*Start anyway* is still possible for advanced users).
  - Removed the misleading "Test RPC" button from *Game Actions*; the Playground now takes your own Application ID and states clearly that Rich Presence does not advance quests.
- **Virtual Xbox 360 controller (default ON)**
  - New `gamepad` module (Windows, `vigem-client` / [ViGEmBus](https://github.com/ViGEm/ViGEmBus/releases)): while at least one dummy is running, the app plugs in a virtual Xbox 360 controller and repeats a 4-second input script (tapping **A** and sweeping the left stick) so games/quests that expect controller input still see activity.
  - Controlled by a toggle on the Home tab, saved in `config.json` as `virtual_gamepad` (defaults to `true` for existing configs). If ViGEmBus is not installed, the dummy still runs and the controller card shows the driver error instead.
- **Discord video quests**
  - New `quests` module and a **Video quests** panel on the Home tab: loads active quests for the signed-in **official Discord desktop app** account, lets you **Accept** a quest, **Watch automatically** (reports increasing watch timestamps to Discord until the target is reached) and **Claim reward**.
  - On Windows the session token is read from the official Discord app's local storage (DPAPI + AES-GCM OSCrypt, LevelDB) and kept **in RAM only** — never written to disk or logged. A manual token field and a *Forget session* button are available as fallback/cleanup.
  - Automating quests can trigger Discord limits — see the account-risk note above.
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
  - Rust backend consolidated into focused modules: `gamelist` (fetch + trim), `executable` (path validation, dummy runner copies, `config.json` for manual executables & Steam entries), `steam` (library detection, ACF generation, safe create/cleanup), `process` (PID-tracked launch/stop, exit events, official vs third-party Discord client detection) and `rpc` (experimental Discord Rich Presence).
  - Frontend trimmed to 24 source files: `HomeView.vue` holds the search box and the inline selected-games list (with status badges), `GameActionsPanel.vue` holds the executable list, Steam dummy box and confirm dialogs, generic `AppDialog.vue` (form or confirm mode) and `AppIcon.vue` replace the separate dialog/icon components, `App.vue` holds the header/navigation/footer directly, duplicated composables are merged (`app-state.ts` = state + toasts + theme, `use-discord.ts` = client detection + RPC) and helpers are consolidated (`lib/platform.ts`, `lib/gamelist.ts` = parsing + search, `src/types.ts`).
  - Deprecated `reqwest 0.11`, `once_cell`, `tauri-plugin-dialog`, `fuse.js` and other unused pieces removed; dependencies updated (Vite 8, Vue 3.5, Tailwind CSS 4, Tauri 2.13, TypeScript 6, Vitest 5).
- **Better UX**
  - Status badges (Running, Steam, Manual, No executable), toasts, busy states, keyboard shortcuts and a compact status line showing the active list source and game count.
  - Dark/light theme toggle is remembered between launches.
  - Logs (capped) and a Playground page for inspecting running dummies and testing Rich Presence with your own Application ID (does not affect quests).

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

0. **Install and open the official Discord desktop app** (Stable, PTB or Canary) and log in. Legcord, Vesktop, Equibop, ArmCord, Dorion, WebCord and the browser version do not count toward quests, even if they show Rich Presence. If you don't have it yet, press **Open official Discord** in *Game Actions*: it starts the installed app or opens discord.com/download.
1. **Find a game**: type its name in the search bar and click **Add game**. The verified badge means the game is in Discord's detectable list.
2. **Select it** in *Selected games*.
3. **Check the Official Discord box** at the top of *Game Actions*: it must say **Running** (green). If it says *Not detected*, press **Open official Discord** (launches the app or its download page), log in, then *Recheck*.
4. **Pick an executable** under *Game Actions*:
   - Discord-registered executables for your platform are listed with a **Play** button.
   - If nothing suitable is listed, click **Manual executable** and enter the relative path of the game's `.exe` (for example `Game.exe` or `Binaries/Win64/Game.exe`). A display label is optional.
   - If Discord only recognises the game through Steam files, click **Steam setup (opt-in)** and fill in the Steam AppID, the install folder name and the executable name (see below).
5. Click **Play**. The app copies the platform dummy runner under `games/<app_id>/...` (or uses the Steam folder for Steam entries) and starts it with the game's title. Without the official Discord app open, a warning dialog explains that quest progress will not count; *Start anyway* still launches the dummy.
6. In the official Discord app, check your profile / **Quests** page: the game should appear as playing and the quest progress starts counting (it can take a minute to show up). Keep both Discord and the dummy running until the quest is complete.
7. Click **Stop** (or close the dummy window/tray icon) when you are done.
8. Click **Remove** next to a selected game to tidy the list (stop running dummies first). You can remove manual executables and Steam entries from the same panel.
9. **Video quests**: scroll to **Video quests** on the Home tab. Press **Load quests** (the app reads the session from the official Discord desktop app on Windows), press **Accept quest** if needed, then **Watch automatically**. When the progress bar reaches 100%, press **Claim reward**. Keep the official Discord app open while it runs. If automatic session detection fails, use **Use a token manually** (kept in RAM only).

### Why isn't my quest progressing?

Check these in order:

1. **Official Discord app, not a third-party client.** The *Official Discord* box must be green. If you only have Legcord/Vesktop/Equibop/ArmCord/Dorion/WebCord or the browser, press **Open official Discord** inside the app (or install from [discord.com/download](https://discord.com/download)), then log in. This is the most common reason: the dummy runs, Rich Presence may even show, but quests are tracked only by Discord's own client.
2. **The dummy is still running.** The status section in *Game Actions* should list the running executable (with PID). If the dummy window or tray icon was closed, press **Play** again.
3. **Discord settings.** In the official app: *Settings → Activity Privacy* → enable **Share your detected activities with others**; *Settings → Registered Games* → the game must be listed and not disabled. Leave the dummy running for 30–60 seconds for the next detection scan.
4. **Right quest type.** The dummy method works for *Play on desktop* quests, and the **Virtual Xbox 360 controller** toggle (default on) keeps controller input active while a dummy runs. *Watch video* quests are handled by the **Video quests** panel on the Home tab; stream, "join a voice channel" or "achievement in activity" quests are different, and *Play on Xbox/console* variants are not supported.
5. **Game has no executable in Discord's list.** Use **Manual executable** with the real `.exe` name/path, or **Steam setup (opt-in)** for games Discord only recognises through Steam files. Some newly promoted games only register from a real Steam library placement.
6. **Test RPC is not a quest shortcut.** Connecting Rich Presence (Playground / the old Test RPC button) only shows an activity; it never advances quests.
7. **Don't spam quests.** Discord has warned accounts and temporarily blocked quests for automation. Use it sparingly and at your own risk.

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
  App.vue                   layout, header/nav/theme toggle, footer, page switch, ToastHost
  types.ts                  shared TypeScript types
  components/               AppDialog, AppIcon, GameActionsPanel (executables + actions),
                            ExecutableDialog, SteamDialog, StatusBadge, ToastHost
  composables/              app-state (state, toasts, theme), use-discord (client detection + RPC),
                            use-game-library, use-user-config, use-running-processes
  lib/                      platform.ts, executable-utils.ts, gamelist.ts (parsing + search) + *.test.ts
  pages/                    HomeView (search + selected list + actions), Playground (diagnostics/logs)
public/gamelist.json        bundled game list (trimmed, generated by scripts/update-gamelist.mjs)
scripts/update-gamelist.mjs refreshes the bundled game list
src-tauri/                  Tauri 2 Rust backend
  src/lib.rs                Tauri commands & app setup
  src/gamelist.rs           fetch + trim Discord detectable list
  src/executable.rs         path validation, dummy runner copies, config.json persistence + custom exe commands
  src/steam.rs              Steam library detection, ACF generation, safe create/cleanup
  src/process.rs            PID-tracked launch/stop, exit events, official vs third-party Discord client detection
  src/rpc.rs                experimental Discord Rich Presence (discord-sdk)
src-win/                    tiny native Windows dummy window/tray runner (C++ via cc)
src-darwin/, src-linux/     macOS/Linux dummy runners
```

### Tests

- `src/lib/*.test.ts` — executable collection rules, gamelist parsing, search normalisation/ranking and gamelist validation (Vitest).
- `src-tauri/src/*.rs` — `#[cfg(test)]` modules inside `executable.rs` (path validation, config handling), `steam.rs` (ACF/VDF/registry parsing, Steam AppID validation), `gamelist.rs` and `process.rs` (Discord client classification) (`cargo test`).

---

## Credits & license

- Original project: [markterence/discord-quest-completer](https://github.com/markterence/discord-quest-completer) (MIT).
- Fork maintenance and updates: [Tk0huynh](https://github.com/Tk0huynh).
- Built with [Tauri](https://tauri.app), [Vue](https://vuejs.org), [Tailwind CSS](https://tailwindcss.com), [Vite](https://vite.dev) and [discord-sdk](https://github.com/discord/rust-sdk).

Licensed under the MIT License — see [LICENSE](LICENSE).
