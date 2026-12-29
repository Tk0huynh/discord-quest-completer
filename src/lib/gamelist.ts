import type { Game, GameExecutable } from '@/types/types';

function asId(value: unknown): string | null {
  if (typeof value === 'string' && value.trim()) return value.trim();
  if (typeof value === 'number' && Number.isFinite(value)) return String(Math.trunc(value));
  return null;
}

function normalizeExecutable(raw: any): GameExecutable | null {
  if (!raw || typeof raw !== 'object') return null;
  const name = typeof raw.name === 'string' ? raw.name.trim() : '';
  const os = typeof raw.os === 'string' ? raw.os.trim() : '';
  if (!name || !os) return null;
  return {
    is_launcher: Boolean(raw.is_launcher),
    name,
    os,
    origin: 'discord',
  };
}

/**
 * Normalizes raw detectable.json style entries (bundled file) into the
 * trimmed `Game[]` shape used by the UI. Invalid entries are dropped and
 * duplicate ids are removed.
 */
export function normalizeGameList(raw: unknown): Game[] {
  if (!Array.isArray(raw)) {
    throw new Error('Game list is not an array');
  }
  const games: Game[] = [];
  const seen = new Set<string>();
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const id = asId((item as any).id);
    const name = typeof (item as any).name === 'string' ? (item as any).name.trim() : '';
    if (!id || !name || seen.has(id)) continue;
    seen.add(id);

    const aliases = Array.isArray((item as any).aliases)
      ? ((item as any).aliases as unknown[])
          .filter((alias): alias is string => typeof alias === 'string')
          .map((alias) => alias.trim())
          .filter(Boolean)
      : [];
    const executables = Array.isArray((item as any).executables)
      ? ((item as any).executables as unknown[])
          .map(normalizeExecutable)
          .filter((exe): exe is GameExecutable => exe !== null)
      : [];

    games.push({ id, name, aliases, executables });
  }
  if (games.length === 0) {
    throw new Error('Game list is empty');
  }
  return games;
}

/** Converts a list returned by the Rust commands into UI games (adds origin). */
export function fromBackendGames(raw: unknown): Game[] {
  return normalizeGameList(raw);
}
