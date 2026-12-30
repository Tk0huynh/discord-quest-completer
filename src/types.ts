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
  /** Emit a virtual Xbox 360 controller while dummy processes run (default true). */
  virtual_gamepad: boolean;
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

/** Result of `get_virtual_gamepad_status` / `set_virtual_gamepad_enabled`. */
export interface VirtualGamepadStatus {
  supported: boolean;
  enabled: boolean;
  active: boolean;
  error: string | null;
}

/** Signed-in Discord account used for video quests (token stays in RAM only). */
export interface QuestAccount {
  id: string;
  username: string;
  global_name: string | null;
  /** `official` (read from the official Discord app) or `manual`. */
  source: string;
}

export interface QuestTaskInfo {
  key: string;
  task_type: string;
  target: number;
}

/** Quest payload from `discord_video_quests`. */
export interface QuestInfo {
  id: string;
  name: string;
  game_name: string;
  publisher: string | null;
  expires_at: string | null;
  enrolled: boolean;
  completed: boolean;
  claimed: boolean;
  is_video: boolean;
  video_task_key: string | null;
  video_task_type: string | null;
  video_target_seconds: number;
  video_progress_seconds: number;
  has_desktop_task: boolean;
  has_console_task: boolean;
  tasks: QuestTaskInfo[];
  rewards: string[];
}

export interface QuestOverview {
  account: QuestAccount;
  video_quests: QuestInfo[];
  other_quests: QuestInfo[];
  enrollment_blocked_until: string | null;
  access_suspended_until: string | null;
}

export interface VideoProgressResult {
  progress_seconds: number;
  completed: boolean;
  claimed: boolean;
}

export type ToastType = 'success' | 'error' | 'warning' | 'info';

export interface Toast {
  id: number;
  type: ToastType;
  message: string;
}
