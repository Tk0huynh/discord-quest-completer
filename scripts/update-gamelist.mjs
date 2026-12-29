#!/usr/bin/env node
/**
 * Refreshes the bundled Discord game list (public/gamelist.json).
 *
 * Sources, in order:
 *   1. Discord's detectable applications API (live, authoritative).
 *   2. The project's GitHub Pages mirror (fallback when Discord is down).
 *
 * The written file only keeps the fields the app uses so the bundle stays
 * small (roughly 2-3 MB instead of 12+ MB).
 *
 * Usage:
 *   node scripts/update-gamelist.mjs [--source discord|mirror] [--out path]
 */
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const DISCORD_URL = 'https://discord.com/api/v10/applications/detectable';
const MIRROR_URL = 'https://markterence.github.io/discord-quest-completer/detectable.json';
const TIMEOUT_MS = 45_000;

const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

function parseArgs(argv) {
  const options = { source: 'auto', out: path.join(rootDir, 'public', 'gamelist.json') };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--source' && argv[i + 1]) {
      options.source = argv[++i];
    } else if (arg === '--out' && argv[i + 1]) {
      options.out = path.resolve(process.cwd(), argv[++i]);
    } else if (arg === '--help' || arg === '-h') {
      console.log('Usage: node scripts/update-gamelist.mjs [--source auto|discord|mirror] [--out <file>]');
      process.exit(0);
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }
  if (!['auto', 'discord', 'mirror'].includes(options.source)) {
    throw new Error(`Invalid --source "${options.source}" (expected auto, discord or mirror)`);
  }
  return options;
}

/** Keeps only the fields used by the app, dedupes ids and drops junk entries. */
export function trimDetectable(raw) {
  if (!Array.isArray(raw)) {
    throw new Error('Game list payload is not an array');
  }
  const seen = new Set();
  const games = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const id =
      typeof item.id === 'string'
        ? item.id.trim()
        : typeof item.id === 'number' && Number.isFinite(item.id)
          ? String(Math.trunc(item.id))
          : '';
    const name = typeof item.name === 'string' ? item.name.trim() : '';
    if (!id || !name || seen.has(id)) continue;
    seen.add(id);

    const aliases = Array.isArray(item.aliases)
      ? item.aliases.filter((alias) => typeof alias === 'string').map((alias) => alias.trim()).filter(Boolean)
      : [];
    const executables = Array.isArray(item.executables)
      ? item.executables
          .filter(
            (exe) =>
              exe &&
              typeof exe === 'object' &&
              typeof exe.name === 'string' &&
              exe.name.trim() &&
              typeof exe.os === 'string' &&
              exe.os.trim(),
          )
          .map((exe) => ({
            is_launcher: Boolean(exe.is_launcher),
            name: exe.name.trim(),
            os: exe.os.trim(),
          }))
      : [];

    games.push({ id, name, aliases, executables });
  }
  if (games.length === 0) {
    throw new Error('Game list payload did not contain any usable games');
  }
  return games;
}

async function fetchJson(url) {
  const response = await fetch(url, {
    headers: {
      Accept: 'application/json',
      'User-Agent': 'discord-quest-completer-gamelist-updater',
    },
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if (!response.ok) {
    throw new Error(`HTTP ${response.status} ${response.statusText}`);
  }
  return await response.json();
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  const sources =
    options.source === 'auto'
      ? [
          { name: 'Discord API', url: DISCORD_URL },
          { name: 'GitHub mirror', url: MIRROR_URL },
        ]
      : options.source === 'discord'
        ? [{ name: 'Discord API', url: DISCORD_URL }]
        : [{ name: 'GitHub mirror', url: MIRROR_URL }];

  const errors = [];
  for (const source of sources) {
    try {
      process.stdout.write(`Fetching game list from ${source.name}... `);
      const raw = await fetchJson(source.url);
      const games = trimDetectable(raw);
      await mkdir(path.dirname(options.out), { recursive: true });
      const serialized = `${JSON.stringify(games)}\n`;
      await writeFile(options.out, serialized, 'utf8');
      const sizeMb = (Buffer.byteLength(serialized) / (1024 * 1024)).toFixed(2);
      console.log(`ok (${games.length.toLocaleString()} games, ${sizeMb} MB)`);
      console.log(`Wrote ${path.relative(rootDir, options.out)} (source: ${source.name})`);
      return;
    } catch (error) {
      console.log(`failed: ${error instanceof Error ? error.message : String(error)}`);
      errors.push(`${source.name}: ${error instanceof Error ? error.message : String(error)}`);
    }
  }

  // Keep the existing bundled file untouched when every source fails.
  try {
    const existing = JSON.parse(await readFile(options.out, 'utf8'));
    console.warn(
      `All sources failed; keeping existing ${path.relative(rootDir, options.out)} (${Array.isArray(existing) ? existing.length.toLocaleString() : '?'} games).`,
    );
  } catch {
    console.warn(`All sources failed and no existing file was found at ${options.out}.`);
  }
  console.error(errors.join('\n'));
  process.exitCode = 1;
}

const isDirectRun = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isDirectRun) {
  main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
