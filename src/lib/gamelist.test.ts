import { describe, expect, it } from 'vitest';
import {
  createSearchIndex,
  normalizeGameList,
  normalizeSearchText,
  searchIndex,
} from './gamelist';
import type { Game } from '@/types';

describe('normalizeGameList', () => {
  it('normalizes fields, drops invalid entries and dedupes ids', () => {
    const games = normalizeGameList([
      {
        id: '356875221078245376',
        name: ' Overwatch ',
        aliases: [' OW ', '', 42],
        executables: [
          { is_launcher: false, name: 'overwatch.exe', os: 'win32', extra: true },
          { name: 'bad-no-os', os: '' },
          null,
        ],
        overlay: true,
      },
      { id: 987654321, name: 'Numeric Id' },
      { id: '356875221078245376', name: 'Duplicate' },
      { id: '', name: 'Missing id' },
      { id: '2', name: '   ' },
      'not-an-object',
    ]);

    expect(games).toHaveLength(2);
    expect(games[0]).toEqual({
      id: '356875221078245376',
      name: 'Overwatch',
      aliases: ['OW'],
      executables: [{ is_launcher: false, name: 'overwatch.exe', os: 'win32', origin: 'discord' }],
    });
    expect(games[1]).toEqual({ id: '987654321', name: 'Numeric Id', aliases: [], executables: [] });
  });

  it('throws for invalid payloads', () => {
    expect(() => normalizeGameList(null)).toThrow();
    expect(() => normalizeGameList({})).toThrow();
    expect(() => normalizeGameList([])).toThrow();
    expect(() => normalizeGameList([{ name: 'No id' }])).toThrow();
  });
});

function game(id: string, name: string, aliases: string[] = [], exeNames: string[] = []): Game {
  return {
    id,
    name,
    aliases,
    executables: exeNames.map((exe) => ({ is_launcher: false, name: exe, os: 'win32', origin: 'discord' })),
  };
}

describe('normalizeSearchText', () => {
  it('lowercases and strips symbols, spaces and trademark signs', () => {
    expect(normalizeSearchText('Sid Meier’s Civilization® VI')).toBe('sidmeierscivilizationvi');
    expect(normalizeSearchText('Spider-Man: Remastered')).toBe('spidermanremastered');
  });

  it('removes diacritics and expands ampersands', () => {
    expect(normalizeSearchText('Pokémon™')).toBe('pokemon');
    expect(normalizeSearchText('Tom & Jerry')).toBe('tomandjerry');
  });

  it('keeps non-latin letters', () => {
    expect(normalizeSearchText('原神 Genshin Impact')).toBe('原神genshinimpact');
    expect(normalizeSearchText('Игра')).toBe('игра');
  });
});

describe('searchIndex', () => {
  const games = [
    game('1', 'Marathon', ['Marathon Classic'], ['marathon.exe']),
    game('2', 'Marvel Rivals', [], ['marvelrival.exe']),
    game('3', 'Spider-Man Remastered', ['Spider-Man'], ['spiderman.exe']),
    game('4', 'Marathon 2: Durandal', [], []),
    game('5', 'The Marathon', [], []),
    game('6', 'Some Game', ['Marathon'], []),
  ];
  const index = createSearchIndex(games);

  it('returns nothing for empty queries', () => {
    expect(searchIndex(index, '   ')).toEqual({ results: [], total: 0 });
    expect(searchIndex(index, '™!!!')).toEqual({ results: [], total: 0 });
  });

  it('ranks exact, prefix, alias and substring matches', () => {
    const { results, total } = searchIndex(index, 'marathon');
    expect(total).toBe(4);
    expect(results.map((g) => g.id)).toEqual(['1', '4', '6', '5']);
  });

  it('matches compacted names, aliases and executable names', () => {
    expect(searchIndex(index, 'spiderman').results[0].id).toBe('3');
    expect(searchIndex(index, 'spider man').results[0].id).toBe('3');
    expect(searchIndex(index, 'marvelrival').results[0].id).toBe('2');
    // "rivalexe" only matches the executable name "marvelrival.exe"
    expect(searchIndex(index, 'rivalexe').results[0].id).toBe('2');
  });

  it('respects the result limit while reporting the total', () => {
    const { results, total } = searchIndex(index, 'mar', 2);
    expect(results).toHaveLength(2);
    expect(total).toBeGreaterThanOrEqual(4);
  });

  it('exposes helper metadata through the index', () => {
    expect(index[0].aliases).toEqual(['marathonclassic']);
    expect(index[0].executables).toEqual(['marathonexe']);
    expect(index[0].nameLength).toBe('marathon'.length);
  });
});
