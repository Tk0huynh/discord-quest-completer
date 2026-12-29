import type { Game } from '@/types/types';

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
    const aliases = (game.aliases ?? [])
      .map(normalizeSearchText)
      .filter(Boolean);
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
