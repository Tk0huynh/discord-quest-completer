<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef } from 'vue';
import { onClickOutside, refDebounced } from '@vueuse/core';
import type { Game, Platform } from '@/types';
import { errorMessage, getCurrentOS, platformLabel } from '@/lib/platform';
import { createSearchIndex, searchIndex } from '@/lib/gamelist';
import { collectExecutables } from '@/lib/executable-utils';
import { addLog, pushToast } from '@/composables/app-state';
import { useGameLibrary } from '@/composables/use-game-library';
import { useUserConfig } from '@/composables/use-user-config';
import { useRunningProcesses } from '@/composables/use-running-processes';
import { useVirtualGamepad } from '@/composables/use-virtual-gamepad';
import AppIcon from '@/components/AppIcon.vue';
import GameActionsPanel from '@/components/GameActionsPanel.vue';
import StatusBadge from '@/components/StatusBadge.vue';
import VideoQuestsPanel from '@/components/VideoQuestsPanel.vue';

const currentPlatform = getCurrentOS() as Platform;

const {
  gameDB,
  sourceLabel,
  gameCount,
  isLoading,
  lastError,
  initializeGameLibrary,
  refreshGameList,
} = useGameLibrary();
const { config, loadConfig } = useUserConfig();
const { runningList } = useRunningProcesses();
const { gamepadStatus, refreshVirtualGamepadStatus, setVirtualGamepadEnabled } = useVirtualGamepad();

// ---- Virtual gamepad toggle ----------------------------------------------
const isUpdatingGamepad = ref(false);

async function handleGamepadToggle(event: Event) {
  const target = event.target as HTMLInputElement;
  const enabled = target.checked;
  if (isUpdatingGamepad.value) return;
  isUpdatingGamepad.value = true;
  try {
    const next = await setVirtualGamepadEnabled(enabled);
    addLog('info', `Virtual Xbox 360 controller ${next.enabled ? 'enabled' : 'disabled'}.`);
    pushToast('success', `Virtual controller ${next.enabled ? 'enabled' : 'disabled'}.`);
    if (next.enabled && next.error) {
      addLog('warning', `Virtual controller could not start: ${next.error}`);
      pushToast('warning', next.error, 7000);
    }
  } catch (error) {
    const message = errorMessage(error);
    target.checked = !enabled;
    addLog('error', `Could not update virtual controller setting: ${message}`);
    pushToast('error', `Could not update virtual controller: ${message}`, 6500);
  } finally {
    isUpdatingGamepad.value = false;
  }
}

const searchContainerRef = useTemplateRef<HTMLElement>('searchContainerRef');
const searchInputRef = useTemplateRef<HTMLInputElement>('searchInputRef');

// ---- Search -------------------------------------------------------------
const searchQuery = ref('');
const debouncedQuery = refDebounced(searchQuery, 120);
const isDropdownOpen = ref(false);

// Index is rebuilt only when the game list changes (cheap enough at ~25k games).
const searchIdx = computed(() => createSearchIndex(gameDB.value));
const outcome = computed(() => searchIndex(searchIdx.value, debouncedQuery.value, 12));
const results = computed(() => outcome.value.results);
const hasQuery = computed(() => debouncedQuery.value.trim().length > 0);

onClickOutside(searchContainerRef, () => {
  isDropdownOpen.value = false;
});

// ---- Selected games ------------------------------------------------------
const selectedGames = ref<Game[]>([]);
const selectedId = ref<string | null>(null);

const selectedGame = computed(
  () => selectedGames.value.find((game) => game.id === selectedId.value) ?? null,
);
const selectedIds = computed(() => new Set(selectedGames.value.map((game) => game.id)));
const runningGameIds = computed(() => new Set(runningList.value.map((process) => process.gameId)));

function platformExeCount(game: Game): number {
  return game.executables.filter((exe) => exe.os === currentPlatform).length;
}

function isInList(game: Game): boolean {
  return selectedIds.value.has(game.id);
}

function selectGame(game: Game) {
  selectedId.value = game.id;
}

function addGame(game: Game) {
  if (!isInList(game)) {
    selectedGames.value = [...selectedGames.value, game];
  }
  selectedId.value = game.id;
  isDropdownOpen.value = false;
  searchQuery.value = '';
  searchInputRef.value?.blur();
}

function removeGame(game: Game) {
  if (runningGameIds.value.has(game.id)) {
    pushToast('warning', `Stop ${game.name} before removing it from the list.`);
    return;
  }
  selectedGames.value = selectedGames.value.filter((entry) => entry.id !== game.id);
  if (selectedId.value === game.id) {
    selectedId.value = selectedGames.value[0]?.id ?? null;
  }
}

// ---- Selected-list badges -------------------------------------------------
function hasSteam(game: Game): boolean {
  return config.value.steam_entries.some((entry) => entry.app_id === game.id);
}

function manualCount(game: Game): number {
  return (config.value.custom_executables[game.id] ?? []).filter(
    (entry) => entry.os === currentPlatform,
  ).length;
}

function needsSetup(game: Game): boolean {
  if (hasSteam(game) || manualCount(game) > 0) return false;
  return collectExecutables(game, config.value, currentPlatform).primary.length === 0;
}

async function handleRefresh() {
  await refreshGameList();
}

// ---- Keyboard shortcuts --------------------------------------------------
function onGlobalKeydown(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null;
  const isTyping =
    target !== null &&
    (target.tagName === 'INPUT' ||
      target.tagName === 'TEXTAREA' ||
      target.tagName === 'SELECT' ||
      target.isContentEditable);

  if ((event.key === '/' && !isTyping) || ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k')) {
    event.preventDefault();
    searchInputRef.value?.focus();
    isDropdownOpen.value = true;
  } else if (event.key === 'Escape' && isDropdownOpen.value) {
    isDropdownOpen.value = false;
    searchInputRef.value?.blur();
  }
}

onMounted(() => {
  window.addEventListener('keydown', onGlobalKeydown);

  void initializeGameLibrary().catch((error) => {
    addLog('error', `Game list initialization failed: ${errorMessage(error)}`);
  });

  void loadConfig().catch((error) => {
    const message = errorMessage(error);
    addLog('error', `Could not load saved settings: ${message}`);
    pushToast('error', `Could not load saved settings: ${message}`, 6500);
  });

  void refreshVirtualGamepadStatus();
});

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onGlobalKeydown);
});
</script>

<template>
  <div class="container mx-auto px-4 py-6">
    <div class="mb-5">
      <h1 class="text-2xl font-bold text-gray-900 dark:text-white">Quest handler</h1>
      <p class="mt-1 text-sm text-gray-500 dark:text-gray-400">
        Pick a Discord-verified game, start its dummy executable, and keep it running with the
        <strong>official Discord desktop app</strong> open while quest progress counts. Use the Playground tab to
        watch logs.
      </p>
    </div>

    <!-- Virtual gamepad (default on) -->
    <div class="mb-5 flex flex-wrap items-center justify-between gap-3 rounded-lg bg-white px-4 py-3 shadow dark:bg-gray-800">
      <div class="min-w-0">
        <div class="flex flex-wrap items-center gap-2">
          <h2 class="text-sm font-semibold text-gray-800 dark:text-gray-100">
            Virtual Xbox 360 controller
          </h2>
          <StatusBadge v-if="!gamepadStatus.supported" tone="gray">Windows only</StatusBadge>
          <StatusBadge v-else-if="gamepadStatus.active" tone="green" dot pulse>Active</StatusBadge>
          <StatusBadge v-else-if="gamepadStatus.enabled" tone="indigo">On · idle</StatusBadge>
          <StatusBadge v-else tone="gray">Off</StatusBadge>
        </div>
        <p class="mt-1 text-xs leading-relaxed text-gray-500 dark:text-gray-400">
          Default ON: while a dummy is running on Windows, the app plugs in a virtual controller and taps A / moves the
          left stick so games and quests receive controller input. Requires ViGEmBus.
        </p>
        <p v-if="gamepadStatus.error" class="mt-1 break-words text-xs text-amber-600 dark:text-amber-400">
          {{ gamepadStatus.error }}
        </p>
      </div>
      <label
        class="inline-flex shrink-0 cursor-pointer items-center gap-2 text-sm text-gray-700 dark:text-gray-200"
        :class="{ 'cursor-not-allowed opacity-60': !gamepadStatus.supported || isUpdatingGamepad }"
      >
        <input
          type="checkbox"
          class="h-4 w-4 accent-indigo-600"
          :checked="gamepadStatus.enabled"
          :disabled="isUpdatingGamepad || !gamepadStatus.supported"
          @change="handleGamepadToggle"
        />
        <span>{{ isUpdatingGamepad ? 'Saving…' : 'Enabled' }}</span>
      </label>
    </div>

    <!-- Search bar -->
    <div class="mb-5">
      <div ref="searchContainerRef" class="relative">
        <div class="relative">
          <input
            ref="searchInputRef"
            v-model="searchQuery"
            type="text"
            role="combobox"
            aria-controls="game-search-results"
            :aria-expanded="isDropdownOpen"
            aria-autocomplete="list"
            autocomplete="off"
            spellcheck="false"
            placeholder="Search Discord verified games… (press / or Ctrl+K)"
            class="w-full rounded-lg border border-gray-300 bg-white px-4 py-2.5 pr-36 text-gray-800 outline-none transition placeholder:text-gray-400 focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/30 dark:border-gray-600 dark:bg-gray-700 dark:text-white dark:placeholder:text-gray-400"
            @focus="isDropdownOpen = true"
            @input="isDropdownOpen = true"
            @keydown.enter.prevent="results.length > 0 && addGame(results[0])"
          />

          <button
            type="button"
            class="absolute right-2 top-1/2 flex -translate-y-1/2 items-center gap-1.5 rounded-md bg-gray-200 px-3 py-1.5 text-xs font-medium text-gray-700 transition-colors hover:bg-gray-300 disabled:cursor-not-allowed disabled:opacity-70 dark:bg-gray-600 dark:text-white dark:hover:bg-gray-500"
            :disabled="isLoading"
            title="Fetch the newest game list from the Discord API (falls back to the GitHub mirror)"
            @click="handleRefresh"
          >
            <span
              v-if="isLoading"
              class="inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-indigo-500"
            ></span>
            {{ isLoading ? 'Refreshing…' : 'Refresh list' }}
          </button>
        </div>

        <!-- Results dropdown -->
        <div
          v-if="isDropdownOpen"
          id="game-search-results"
          role="listbox"
          class="absolute z-50 mt-1 w-full overflow-hidden rounded-lg border border-gray-300 bg-white shadow-lg dark:border-gray-600 dark:bg-gray-800"
        >
          <div class="max-h-80 overflow-y-auto">
            <div
              v-if="!searchQuery.trim()"
              class="p-3 text-sm leading-relaxed text-gray-500 dark:text-gray-400"
            >
              Search {{ gameCount.toLocaleString() }} games by name, alias, or executable.
              <span class="whitespace-nowrap">
                Press <kbd class="rounded border border-gray-300 px-1 text-[11px] dark:border-gray-600">/</kbd>
                or <kbd class="rounded border border-gray-300 px-1 text-[11px] dark:border-gray-600">Ctrl</kbd>+<kbd class="rounded border border-gray-300 px-1 text-[11px] dark:border-gray-600">K</kbd>
                to jump here.
              </span>
              <kbd class="rounded border border-gray-300 px-1 text-[11px] dark:border-gray-600">Enter</kbd> adds the top result.
            </div>

            <template v-else-if="results.length > 0">
              <button
                v-for="game in results"
                :key="game.id"
                type="button"
                role="option"
                :aria-selected="isInList(game)"
                class="flex w-full items-center justify-between gap-3 border-b border-gray-200 px-3 py-2.5 text-left transition-colors last:border-b-0 hover:bg-gray-100 dark:border-gray-700 dark:hover:bg-gray-700/70"
                @click="addGame(game)"
              >
                <div class="min-w-0">
                  <div class="flex items-center gap-1.5">
                    <span class="truncate font-medium text-gray-800 dark:text-white">{{ game.name }}</span>
                    <AppIcon
                      v-if="platformExeCount(game) > 0"
                      name="verified"
                      class="h-3.5 w-3.5 shrink-0 text-indigo-500 dark:text-indigo-400"
                    />
                    <StatusBadge v-else tone="amber">No {{ platformLabel(currentPlatform) }} exe</StatusBadge>
                  </div>
                  <div class="mt-1 truncate text-xs text-gray-500 dark:text-gray-400">
                    ID {{ game.id }} · {{ platformExeCount(game) }} {{ platformLabel(currentPlatform) }} exe ·
                    {{ game.executables.length }} total
                    <template v-if="game.aliases && game.aliases.length > 0">
                      · aka {{ game.aliases.slice(0, 2).join(', ') }}
                    </template>
                  </div>
                </div>
                <span
                  class="shrink-0 rounded-md px-2.5 py-1 text-xs font-medium"
                  :class="
                    isInList(game)
                      ? 'bg-emerald-100 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-300'
                      : 'bg-indigo-600 text-white'
                  "
                >
                  {{ isInList(game) ? 'Added ✓' : 'Add' }}
                </span>
              </button>
            </template>

            <div v-else class="p-3 text-sm text-gray-500 dark:text-gray-400">
              No games match “{{ debouncedQuery }}”. Try a shorter name, an alias, or an executable name.
            </div>
          </div>

          <div
            v-if="hasQuery && results.length > 0"
            class="border-t border-gray-200 bg-gray-50 px-3 py-1.5 text-[11px] text-gray-500 dark:border-gray-700 dark:bg-gray-900/50 dark:text-gray-400"
          >
            Showing {{ results.length }} of {{ outcome.total.toLocaleString() }} matches
            <template v-if="outcome.total > results.length"> — keep typing to narrow down</template>
          </div>
        </div>
      </div>

      <!-- Game list status line -->
      <div class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-gray-500 dark:text-gray-400">
        <span>
          Source: <span class="font-medium text-gray-600 dark:text-gray-300">{{ sourceLabel }}</span>
        </span>
        <span>{{ gameCount.toLocaleString() }} games</span>
        <span
          v-if="isLoading"
          class="inline-flex items-center gap-1 text-indigo-500 dark:text-indigo-400"
        >
          <span class="inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-indigo-500"></span>
          Checking Discord API and mirror…
        </span>
        <span v-else-if="lastError" class="text-amber-600 dark:text-amber-400" :title="lastError">
          Live refresh failed — keeping the current list
        </span>
      </div>
    </div>

    <!-- Two-column layout -->
    <div class="grid grid-cols-1 gap-6 md:grid-cols-2">
      <!-- Selected games -->
      <div class="self-start rounded-lg bg-white p-4 shadow dark:bg-gray-800">
        <div class="mb-3 flex items-center justify-between gap-2">
          <h2 class="text-lg font-bold text-gray-900 dark:text-white">Selected games</h2>
          <span class="text-xs text-gray-500 dark:text-gray-400">
            {{ selectedGames.length }} {{ selectedGames.length === 1 ? 'game' : 'games' }}
          </span>
        </div>

        <div
          v-if="selectedGames.length === 0"
          class="rounded-lg border border-dashed border-gray-300 py-10 text-center text-sm text-gray-500 dark:border-gray-600 dark:text-gray-400"
        >
          No games selected yet.<br />
          Search above and add a game to get started.
        </div>

        <ul v-else class="space-y-2">
          <li v-for="game in selectedGames" :key="game.id">
            <div
              role="button"
              tabindex="0"
              class="cursor-pointer rounded-lg border p-3 transition-all duration-150 ease-in-out"
              :class="
                selectedId === game.id
                  ? 'border-indigo-400 bg-indigo-50/50 ring-1 ring-indigo-400/40 dark:border-indigo-500/60 dark:bg-indigo-500/10'
                  : 'border-gray-200 hover:bg-gray-50 dark:border-gray-700 dark:hover:bg-gray-700/40'
              "
              @click="selectGame(game)"
              @keydown.enter.prevent="selectGame(game)"
              @keydown.space.prevent="selectGame(game)"
            >
              <div class="flex items-start justify-between gap-2">
                <div class="min-w-0">
                  <div class="flex items-center gap-1.5">
                    <span class="truncate font-medium text-gray-800 dark:text-white">{{ game.name }}</span>
                    <AppIcon name="verified" class="h-4 w-4 shrink-0 text-indigo-500 dark:text-indigo-400" />
                  </div>
                  <div class="mt-1.5 flex flex-wrap items-center gap-1.5">
                    <StatusBadge v-if="runningGameIds.has(game.id)" tone="green" dot pulse>Running</StatusBadge>
                    <StatusBadge v-if="hasSteam(game)" tone="indigo">Steam</StatusBadge>
                    <StatusBadge v-if="manualCount(game) > 0" tone="blue">Manual</StatusBadge>
                    <StatusBadge v-if="needsSetup(game)" tone="amber">No executable</StatusBadge>
                  </div>
                </div>
                <button
                  type="button"
                  class="shrink-0 rounded px-1.5 py-0.5 text-xs text-red-400 transition-colors hover:bg-red-50 hover:text-red-600 disabled:cursor-not-allowed disabled:opacity-40 dark:hover:bg-red-500/10"
                  :disabled="runningGameIds.has(game.id)"
                  :title="runningGameIds.has(game.id) ? 'Stop the game before removing it' : 'Remove from list'"
                  @click.stop="removeGame(game)"
                >
                  Remove
                </button>
              </div>
            </div>
          </li>
        </ul>
      </div>

      <GameActionsPanel :game="selectedGame" />
    </div>

    <VideoQuestsPanel />
  </div>
</template>
