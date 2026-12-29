import { describe, expect, it } from 'vitest';
import { normalizeGameList } from './gamelist';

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
