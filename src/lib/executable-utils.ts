import type {
  AppConfig,
  Game,
  GameExecutable,
  Platform,
  SteamEntryInfo,
} from '@/types/types';

const INVALID_PATH_CHARS = /[<>:"|?*]/;
const RESERVED_WINDOWS_NAMES = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i;

/** Converts backslashes to forward slashes and trims whitespace. */
export function unifySlashes(input: string): string {
  return input.trim().replace(/\\/g, '/');
}

export function splitExecutablePath(name: string): { parent: string; filename: string } {
  const unified = unifySlashes(name);
  const index = unified.lastIndexOf('/');
  if (index === -1) return { parent: '', filename: unified };
  return { parent: unified.slice(0, index), filename: unified.slice(index + 1) };
}

export function parentOf(name: string): string {
  return splitExecutablePath(name).parent;
}

export function filenameOf(name: string): string {
  return splitExecutablePath(name).filename;
}

/** Folder/file segments without the extension on the last segment. */
export function displaySegments(name: string): string[] {
  const segments = unifySlashes(name).split('/').filter(Boolean);
  if (segments.length === 0) return [];
  const last = segments[segments.length - 1];
  const dot = last.lastIndexOf('.');
  const stem = dot > 0 ? last.slice(0, dot) : last;
  return [...segments.slice(0, -1), stem];
}

/** Human readable label for an executable row. */
export function executableDisplayName(executable: GameExecutable): string {
  const custom = executable.label?.trim();
  if (custom) return custom;
  const { filename } = splitExecutablePath(executable.name);
  const dot = filename.lastIndexOf('.');
  return dot > 0 ? filename.slice(0, dot) : filename;
}

/** Quick client-side check mirroring the Rust validation. Returns an error message or null. */
export function validateRelativeExecutable(input: string): string | null {
  const trimmed = input.trim();
  if (!trimmed) return 'Enter an executable name, for example Game.exe';
  if (trimmed.length > 240) return 'Path is too long (max 240 characters)';
  const unified = trimmed.replace(/\\/g, '/');
  if (unified.startsWith('/')) return 'Use a path relative to the game folder (no leading slash)';
  if (/^[a-zA-Z]:/.test(unified)) return 'Do not include a drive letter';

  for (const raw of unified.split('/')) {
    const segment = raw.trim();
    if (!segment) return 'Path contains an empty folder or file name';
    if (segment === '.' || segment === '..') return "Path cannot contain '.' or '..'";
    const hasInvalidChar = [...segment].some((char) => {
      const code = char.charCodeAt(0);
      return code < 32 || code === 127 || INVALID_PATH_CHARS.test(char);
    });
    if (hasInvalidChar) return `Invalid character in "${segment}"`;
    if (segment.endsWith(' ') || segment.endsWith('.')) {
      return `"${segment}" cannot end with a space or a dot`;
    }
    const stem = segment.split('.')[0].trimEnd();
    if (RESERVED_WINDOWS_NAMES.test(stem)) return `"${segment}" is a reserved Windows name`;
  }
  return null;
}

export function isUsableExecutableName(name: string): boolean {
  return validateRelativeExecutable(name) === null;
}

/** Suggests a folder name for steamapps/common based on the game name. */
export function suggestInstallDir(gameName: string): string {
  const cleaned = gameName
    .replace(/[™®©]/g, '')
    .replace(/[<>:"/\\|?*\u0000-\u001f]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/[. ]+$/g, '');
  const limited = cleaned.slice(0, 60).trim();
  if (!limited) return 'Game';
  if (RESERVED_WINDOWS_NAMES.test(limited.split('.')[0].trim())) return `${limited}_`;
  return limited;
}

/** Suggests a dummy executable name such as `Marathon.exe`. */
export function suggestExeName(
  gameName: string,
  executables: GameExecutable[],
  platform: Platform,
): string {
  const existing = executables.find(
    (exe) => exe.origin === 'discord' && exe.os === platform && isUsableExecutableName(exe.name),
  );
  if (existing) return existing.name;

  const words = gameName
    .replace(/[™®©]/g, '')
    .split(/[^A-Za-z0-9]+/)
    .filter(Boolean)
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join('')
    .slice(0, 40);
  return `${words || 'Game'}.exe`;
}

/** Key used by the Rust process tracker and the UI running map. */
export function executableKey(gameId: string, executable: Pick<GameExecutable, 'origin' | 'name'>): string {
  return `${gameId}|${executable.origin}|${executable.name}`;
}

export function getCustomExecutables(config: AppConfig, appId: string): GameExecutable[] {
  const entries = config.custom_executables[appId] ?? [];
  return entries.map((entry) => ({
    is_launcher: false,
    name: unifySlashes(entry.name),
    os: entry.os,
    label: entry.label ?? null,
    origin: 'manual' as const,
  }));
}

export function getSteamEntry(config: AppConfig, appId: string): SteamEntryInfo | undefined {
  return config.steam_entries.find((entry) => entry.app_id === appId);
}

export interface CollectedExecutables {
  /** Executables for the current platform (Discord + manual + Steam). */
  primary: GameExecutable[];
  /** Discord executables registered for other platforms, shown as a fallback. */
  fallback: GameExecutable[];
  usingCrossPlatformFallback: boolean;
  discordPlatformCount: number;
  hasManualOrSteam: boolean;
}

/**
 * Merges Discord-registered executables with user-configured ones (manual exe
 * and opt-in Steam dummy) for the current platform.
 */
export function collectExecutables(
  game: Game,
  config: AppConfig,
  currentPlatform: Platform,
): CollectedExecutables {
  const discord = game.executables
    .filter((exe) => exe.origin === 'discord' && isUsableExecutableName(exe.name))
    .map((exe) => ({ ...exe, name: unifySlashes(exe.name) }));

  const discordForPlatform = discord.filter((exe) => exe.os === currentPlatform);
  const discordForOtherPlatforms = discord.filter((exe) => exe.os !== currentPlatform);
  const customForPlatform = getCustomExecutables(config, game.id).filter(
    (exe) => exe.os === currentPlatform,
  );
  const steamEntry = getSteamEntry(config, game.id);
  const steamExecutable: GameExecutable[] = steamEntry
    ? [
        {
          is_launcher: false,
          name: unifySlashes(steamEntry.executable_name),
          os: currentPlatform,
          label: `Steam dummy (AppID ${steamEntry.steam_app_id})`,
          origin: 'steam',
          steam: steamEntry,
        },
      ]
    : [];

  // Non-launcher executables are listed first, launchers keep their badge.
  const sortByLauncher = (list: GameExecutable[]) =>
    [...list].sort((a, b) => Number(a.is_launcher) - Number(b.is_launcher));

  return {
    primary: [...sortByLauncher(discordForPlatform), ...customForPlatform, ...steamExecutable],
    fallback: sortByLauncher(discordForOtherPlatforms),
    usingCrossPlatformFallback: discordForPlatform.length === 0 && discordForOtherPlatforms.length > 0,
    discordPlatformCount: discordForPlatform.length,
    hasManualOrSteam: customForPlatform.length > 0 || steamExecutable.length > 0,
  };
}

export const ORIGIN_LABELS: Record<GameExecutable['origin'], string> = {
  discord: 'Discord',
  manual: 'Manual',
  steam: 'Steam',
};
