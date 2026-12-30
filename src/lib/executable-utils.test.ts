import { describe, expect, it } from 'vitest';
import {
  collectExecutables,
  displaySegments,
  executableDisplayName,
  executableKey,
  suggestExeName,
  suggestInstallDir,
  validateRelativeExecutable,
} from './executable-utils';
import type { AppConfig, Game, SteamEntryInfo } from '@/types';

function exe(name: string, os: string, extra: Record<string, unknown> = {}) {
  return { is_launcher: false, name, os, origin: 'discord' as const, ...extra };
}

describe('validateRelativeExecutable', () => {
  it('accepts plain and nested relative names', () => {
    expect(validateRelativeExecutable('game.exe')).toBeNull();
    expect(validateRelativeExecutable('Binaries\\Win64\\Game.exe')).toBeNull();
    expect(validateRelativeExecutable('classic marathon/classic marathon steam.exe')).toBeNull();
  });

  it('rejects unsafe or malformed paths', () => {
    expect(validateRelativeExecutable('')).not.toBeNull();
    expect(validateRelativeExecutable('/abs/game.exe')).not.toBeNull();
    expect(validateRelativeExecutable('C:\\Games\\game.exe')).not.toBeNull();
    expect(validateRelativeExecutable('../escape.exe')).not.toBeNull();
    expect(validateRelativeExecutable('bin/../escape.exe')).not.toBeNull();
    expect(validateRelativeExecutable('bin//game.exe')).not.toBeNull();
    expect(validateRelativeExecutable('bin/game?.exe')).not.toBeNull();
    expect(validateRelativeExecutable('name.')).not.toBeNull();
    expect(validateRelativeExecutable('CON.exe')).not.toBeNull();
    expect(validateRelativeExecutable('lpt1')).not.toBeNull();
  });
});

describe('display helpers', () => {
  it('splits segments and strips the extension only on the file', () => {
    expect(displaySegments('Binaries\\Win64\\Game.exe')).toEqual(['Binaries', 'Win64', 'Game']);
    expect(displaySegments('game.exe')).toEqual(['game']);
  });

  it('uses a custom label when present', () => {
    expect(executableDisplayName(exe('bin/Game.exe', 'win32', { label: 'DirectX 11' }))).toBe('DirectX 11');
    expect(executableDisplayName(exe('bin/Game.exe', 'win32'))).toBe('Game');
  });
});

describe('suggestions', () => {
  it('sanitizes install folder names', () => {
    expect(suggestInstallDir('Marathon®')).toBe('Marathon');
    expect(suggestInstallDir('  Shift   at Midnight: Prologue ')).toBe('Shift at Midnight Prologue');
    expect(suggestInstallDir('???')).toBe('Game');
    expect(suggestInstallDir('con')).toBe('con_');
  });

  it('suggests exe names from Discord executables or the title', () => {
    const game: Game = {
      id: '1',
      name: 'Shift at Midnight',
      executables: [
        exe('linux/game.x86_64', 'linux'),
        exe('ShiftAtMidnight.exe', 'win32'),
      ],
    };
    expect(suggestExeName('Shift at Midnight', game.executables, 'win32')).toBe('ShiftAtMidnight.exe');
    expect(suggestExeName('The 100% Game!', [], 'win32')).toBe('The100Game.exe');
    expect(suggestExeName('???', [], 'win32')).toBe('Game.exe');
  });
});

describe('collectExecutables', () => {
  const steamEntry: SteamEntryInfo = {
    app_id: '100',
    steam_app_id: '12345',
    game_name: 'Shift at Midnight',
    install_dir: 'Shift at Midnight',
    executable_name: 'ShiftAtMidnight.exe',
    steamapps_path: 'D:/Steam/steamapps',
    game_dir: 'D:/Steam/steamapps/common/Shift at Midnight',
    executable_path: 'D:/Steam/steamapps/common/Shift at Midnight/ShiftAtMidnight.exe',
    acf_path: 'D:/Steam/steamapps/appmanifest_12345.acf',
    created_at: 1,
  };

  const baseConfig = (): AppConfig => ({
    custom_executables: {},
    steam_entries: [],
    steam_library: null,
    virtual_gamepad: true,
  });

  it('merges Discord platform executables with manual and Steam entries', () => {
    const game: Game = {
      id: '100',
      name: 'Shift at Midnight',
      executables: [
        exe('linux/game.x86_64', 'linux'),
        exe('launcher.exe', 'win32', { is_launcher: true }),
        exe('Game.exe', 'win32'),
        exe('C:\\bad:name.exe', 'win32'),
      ],
    };
    const config = baseConfig();
    config.custom_executables['100'] = [{ name: 'manual/Game.exe', os: 'win32', label: 'Manual' }];
    config.steam_entries = [steamEntry];

    const collected = collectExecutables(game, config, 'win32');
    expect(collected.primary.map((e) => `${e.origin}:${e.name}`)).toEqual([
      'discord:Game.exe',
      'discord:launcher.exe',
      'manual:manual/Game.exe',
      'steam:ShiftAtMidnight.exe',
    ]);
    expect(collected.fallback.map((e) => e.name)).toEqual(['linux/game.x86_64']);
    expect(collected.usingCrossPlatformFallback).toBe(false);
    expect(collected.discordPlatformCount).toBe(2);
    expect(collected.hasManualOrSteam).toBe(true);
    expect(collected.primary[3].steam?.steam_app_id).toBe('12345');
  });

  it('falls back to other-platform Discord executables and flags it', () => {
    const game: Game = {
      id: '200',
      name: 'Mac Only',
      executables: [exe('Game.app', 'darwin'), exe('game.exe', 'win32', { is_launcher: true })],
    };
    const collected = collectExecutables(game, baseConfig(), 'linux');
    expect(collected.primary).toEqual([]);
    expect(collected.fallback.map((e) => e.name)).toEqual(['Game.app', 'game.exe']);
    expect(collected.usingCrossPlatformFallback).toBe(true);
    expect(collected.discordPlatformCount).toBe(0);
  });

  it('omits custom executables saved for another platform', () => {
    const game: Game = { id: '300', name: 'Empty', executables: [] };
    const config = baseConfig();
    config.custom_executables['300'] = [{ name: 'Game.exe', os: 'win32' }];
    expect(collectExecutables(game, config, 'linux').primary).toEqual([]);
    expect(collectExecutables(game, config, 'win32').primary).toHaveLength(1);
  });
});

describe('executableKey', () => {
  it('distinguishes origin and path', () => {
    expect(executableKey('1', { origin: 'discord', name: 'Game.exe' })).toBe('1|discord|Game.exe');
    expect(executableKey('1', { origin: 'manual', name: 'Game.exe' })).not.toBe(
      executableKey('1', { origin: 'steam', name: 'Game.exe' }),
    );
  });
});
