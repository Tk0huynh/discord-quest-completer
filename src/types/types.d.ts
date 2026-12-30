export type ExecutableOrigin = 'discord' | 'manual' | 'steam';

export type Platform = 'win32' | 'darwin' | 'linux' | string;

/** Persisted Steam dummy entry (serde snake_case from the Rust backend). */
export interface SteamEntryInfo {
  app_id: string;
  steam_app_id: string;
  game_name: string;
  install_dir: string;
  executable_name: string;
  steamapps_path: string;
  game_dir: string;
  executable_path: string;
  acf_path: string;
  created_at: number;
}

export interface SteamLibrary {
  steamapps_path: string;
  steam_root: string;
  source: string;
}

export interface CreateSteamEntryParams {
  app_id: string;
  steam_app_id: string;
  game_name: string;
  install_dir: string;
  executable_name: string;
  steamapps_path: string;
}

/** Entry stored in config.json under custom_executables[appId]. */
export interface CustomExecutable {
  name: string;
  os: Platform;
  label?: string | null;
}

export interface AppConfig {
  custom_executables: Record<string, CustomExecutable[]>;
  steam_entries: SteamEntryInfo[];
  steam_library?: string | null;
}

export interface RemoveSteamEntryResult {
  config: AppConfig;
  warnings: string[];
}

/** Executable as shown in the UI (Discord list + custom + Steam merged). */
export interface GameExecutable {
  is_launcher: boolean;
  name: string;
  os: Platform;
  label?: string | null;
  origin: ExecutableOrigin;
  steam?: SteamEntryInfo;
}

export interface Game {
  id: string;
  name: string;
  aliases?: string[];
  executables: GameExecutable[];
}

export type GameListSource = 'discord' | 'mirror' | 'bundled';

export interface RunningProcessInfo {
  key: string;
  gameId: string;
  gameName: string;
  executableName: string;
  origin: ExecutableOrigin;
  title: string;
  pid: number | null;
  startedAt: number;
}

/** Result of `detect_discord_clients` in the Rust backend. */
export interface DiscordClientStatus {
  official_running: boolean;
  other_clients: string[];
  error: string | null;
}

export type ToastType = 'success' | 'error' | 'warning' | 'info';

export interface Toast {
  id: number;
  type: ToastType;
  message: string;
}
