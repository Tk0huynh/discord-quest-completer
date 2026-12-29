import { computed, ref, shallowRef } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { Game, GameListSource } from '@/types/types';
import { fromBackendGames, normalizeGameList } from '@/lib/gamelist';
import { errorMessage } from '@/lib/runtime';
import { addLog } from './app-state';
import { pushToast } from './use-toasts';

export const GAME_LIST_SOURCE_LABELS: Record<GameListSource, string> = {
  discord: 'Discord API',
  mirror: 'GitHub mirror',
  bundled: 'Bundled list (offline)',
};

const BUNDLED_URL = '/gamelist.json';

const gameDB = shallowRef<Game[]>([]);
const source = ref<GameListSource | null>(null);
const isLoading = ref(false);
const lastError = ref<string | null>(null);
const lastUpdated = ref<number | null>(null);

let bundledPromise: Promise<Game[]> | null = null;
let initPromise: Promise<void> | null = null;

async function loadBundledGames(): Promise<Game[]> {
  if (!bundledPromise) {
    bundledPromise = fetch(BUNDLED_URL, { cache: 'no-store' })
      .then(async (response) => {
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        return normalizeGameList(await response.json());
      })
      .catch((error) => {
        bundledPromise = null;
        throw error;
      });
  }
  return bundledPromise;
}

async function fetchLive(sourceName: 'discord' | 'mirror'): Promise<Game[]> {
  const command =
    sourceName === 'discord' ? 'fetch_gamelist_from_discord' : 'fetch_gamelist_from_mirror';
  const raw = await invoke<unknown>(command);
  return fromBackendGames(raw);
}

/**
 * Refreshes the live game list: Discord API first, GitHub mirror as fallback.
 * Keeps the current list (bundled or previous live list) when both fail.
 */
async function refreshGameList(options: { silent?: boolean } = {}): Promise<boolean> {
  if (isLoading.value) return false;
  isLoading.value = true;
  lastError.value = null;

  try {
    let games: Game[] | null = null;
    let usedSource: GameListSource = 'discord';
    let discordError = '';

    try {
      games = await fetchLive('discord');
    } catch (error) {
      discordError = errorMessage(error);
      addLog('warning', `Discord game list request failed: ${discordError}`);
    }

    if (!games) {
      try {
        games = await fetchLive('mirror');
        usedSource = 'mirror';
      } catch (error) {
        lastError.value = errorMessage(error) || discordError || 'Unknown error';
        addLog('error', `Game list refresh failed: ${lastError.value}`);
        if (!options.silent) {
          pushToast('error', `Could not refresh the game list: ${lastError.value}`, 6500);
        }
        return false;
      }
    }

    gameDB.value = games;
    source.value = usedSource;
    lastUpdated.value = Date.now();
    addLog('info', `Game list loaded from ${GAME_LIST_SOURCE_LABELS[usedSource]} (${games.length.toLocaleString()} games)`);

    if (!options.silent) {
      pushToast('success', `Game list updated from ${GAME_LIST_SOURCE_LABELS[usedSource]} (${games.length.toLocaleString()} games).`);
    }
    return true;
  } finally {
    isLoading.value = false;
  }
}

/**
 * Loads the bundled list immediately (works offline), then refreshes from the
 * live sources in the background.
 */
async function initializeGameLibrary(): Promise<void> {
  if (gameDB.value.length === 0) {
    try {
      const bundled = await loadBundledGames();
      if (gameDB.value.length === 0) {
        gameDB.value = bundled;
        source.value = 'bundled';
        addLog('info', `Bundled game list loaded (${bundled.length.toLocaleString()} games)`);
      }
    } catch (error) {
      addLog('error', `Failed to load the bundled game list: ${errorMessage(error)}`);
    }
  }

  if (!initPromise) {
    initPromise = refreshGameList({ silent: true }).then(() => undefined);
  }
  await initPromise;
}

export function useGameLibrary() {
  const gameCount = computed(() => gameDB.value.length);
  const sourceLabel = computed(() =>
    source.value ? GAME_LIST_SOURCE_LABELS[source.value] : 'Loading…',
  );

  return {
    gameDB,
    source,
    sourceLabel,
    gameCount,
    isLoading,
    lastError,
    lastUpdated,
    initializeGameLibrary,
    refreshGameList,
  };
}
