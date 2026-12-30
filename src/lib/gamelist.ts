import type { Game, GameExecutable } from '@/types';

// ---- Bundled / remote list normalization ---------------------------------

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

// ---- Search index --------------------------------------------------------

export interface IndexedGame {
  game: Game;
  name: string;
  aliases: string[];
  executables: string[];
  nameLength: number;
}

/**
 * Normalizes text for matching: lowercase, strip diacritics, turn `&` into
 * `and`, drop symbols/punctuation/spaces so "Spider-Man" matches "spiderman".
 */
export function normalizeSearchText(input: string): string {
  return input
    .replace(/[™®©]/g, '')
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/&/g, ' and ')
    .replace(/[^\p{L}\p{N}]+/gu, '');
}

export function createSearchIndex(games: Game[]): IndexedGame[] {
  return games.map((game) => {
    const name = normalizeSearchText(game.name);
    const aliases = (game.aliases ?? []).map(normalizeSearchText).filter(Boolean);
    const executables = Array.from(
      new Set(game.executables.map((exe) => normalizeSearchText(exe.name)).filter(Boolean)),
    );
    return { game, name, aliases, executables, nameLength: name.length };
  });
}

export interface SearchOutcome {
  results: Game[];
  total: number;
}

/**
 * Single-pass substring search over the pre-built index. Fast enough to run
 * on every keystroke over 25k+ games without a fuzzy-search library.
 */
export function searchIndex(index: IndexedGame[], rawQuery: string, limit = 12): SearchOutcome {
  const query = normalizeSearchText(rawQuery);
  if (!query) return { results: [], total: 0 };

  const matches: { game: Game; score: number; length: number; name: string }[] = [];
  for (const entry of index) {
    let score = Infinity;
    if (entry.name === query) score = 0;
    else if (entry.name.startsWith(query)) score = 10;
    else if (entry.aliases.some((alias) => alias === query)) score = 15;
    else if (entry.aliases.some((alias) => alias.startsWith(query))) score = 20;
    else if (entry.name.includes(query)) score = 30;
    else if (entry.aliases.some((alias) => alias.includes(query))) score = 40;
    else if (entry.executables.some((exe) => exe.includes(query))) score = 50;
    if (score === Infinity) continue;

    matches.push({
      game: entry.game,
      score,
      length: entry.nameLength,
      name: entry.game.name,
    });
  }

  matches.sort(
    (a, b) => a.score - b.score || a.length - b.length || a.name.localeCompare(b.name),
  );
  return {
    results: matches.slice(0, limit).map((match) => match.game),
    total: matches.length,
  };
}
