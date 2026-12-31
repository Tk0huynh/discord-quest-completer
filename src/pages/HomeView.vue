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

async function handleGamepadToggle(enabled: boolean) {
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

function hasBadges(game: Game): boolean {
  return (
    runningGameIds.value.has(game.id) ||
    hasSteam(game) ||
    manualCount(game) > 0 ||
    needsSetup(game)
  );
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
  <div class="mx-auto w-full max-w-3xl px-5 pb-24 pt-8">
    <!-- Search -->
    <div ref="searchContainerRef" class="relative">
      <div
        class="flex items-center gap-3 border-b border-zinc-300 pb-2 transition-colors focus-within:border-zinc-900 dark:border-zinc-700 dark:focus-within:border-zinc-300"
      >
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
          placeholder="Search games…"
          class="min-w-0 flex-1 bg-transparent text-base outline-none placeholder:text-zinc-400 dark:placeholder:text-zinc-600"
          @focus="isDropdownOpen = true"
          @input="isDropdownOpen = true"
          @keydown.enter.prevent="results.length > 0 && addGame(results[0])"
        />
        <button
          type="button"
          class="link shrink-0"
          :disabled="isLoading"
          title="Fetch the newest game list from the Discord API"
          @click="handleRefresh"
        >
          {{ isLoading ? 'Refreshing…' : 'Refresh' }}
        </button>
      </div>

      <!-- Results -->
      <div
        v-if="isDropdownOpen"
        id="game-search-results"
        role="listbox"
        class="absolute z-50 mt-2 w-full overflow-hidden rounded-md border border-zinc-200 bg-white shadow-lg dark:border-zinc-800 dark:bg-zinc-950"
      >
        <div class="max-h-80 overflow-y-auto">
          <p
            v-if="!searchQuery.trim()"
            class="px-3 py-2.5 text-[11px] text-zinc-400 dark:text-zinc-500"
          >
            {{ gameCount.toLocaleString() }} games indexed · press
            <kbd class="font-sans text-zinc-500 dark:text-zinc-400">/</kbd> or
            <kbd class="font-sans text-zinc-500 dark:text-zinc-400">Ctrl K</kbd> to focus ·
            <kbd class="font-sans text-zinc-500 dark:text-zinc-400">Enter</kbd> adds the first match
          </p>

          <template v-else-if="results.length > 0">
            <button
              v-for="game in results"
              :key="game.id"
              type="button"
              role="option"
              :aria-selected="isInList(game)"
              class="flex w-full cursor-pointer items-center justify-between gap-3 border-b border-zinc-100 px-3 py-2 text-left transition-colors last:border-b-0 hover:bg-zinc-50 dark:border-zinc-800/80 dark:hover:bg-zinc-900"
              @click="addGame(game)"
            >
              <div class="min-w-0">
                <div class="truncate text-sm text-zinc-900 dark:text-zinc-100">{{ game.name }}</div>
                <div class="mt-0.5 truncate text-[11px] text-zinc-400 dark:text-zinc-500">
                  ID {{ game.id }} · {{ platformExeCount(game) }} {{ platformLabel(currentPlatform) }} exe
                  <template v-if="platformExeCount(game) === 0"> (none)</template>
                  <template v-if="game.aliases && game.aliases.length > 0">
                    · {{ game.aliases.slice(0, 2).join(', ') }}
                  </template>
                </div>
              </div>
              <span
                class="shrink-0 text-xs"
                :class="
                  isInList(game)
                    ? 'text-zinc-400 dark:text-zinc-500'
                    : 'font-medium text-zinc-900 dark:text-zinc-100'
                "
              >
                {{ isInList(game) ? 'Added' : 'Add' }}
              </span>
            </button>
          </template>

          <p v-else class="px-3 py-2.5 text-xs text-zinc-400 dark:text-zinc-500">
            No games match “{{ debouncedQuery }}”.
          </p>
        </div>
      </div>
    </div>

    <!-- Game list status -->
    <div
      class="mt-2 flex flex-wrap items-center justify-between gap-x-3 gap-y-1 text-[11px] text-zinc-400 dark:text-zinc-500"
    >
      <span>{{ gameCount.toLocaleString() }} games · {{ sourceLabel }}</span>
      <span v-if="isLoading">Refreshing…</span>
      <span v-else-if="lastError" :title="lastError">Live refresh failed — using cached list</span>
    </div>

    <!-- Virtual gamepad -->
    <div
      class="mt-6 flex flex-wrap items-center justify-between gap-3 border-y border-zinc-200 py-2.5 dark:border-zinc-800"
    >
      <div class="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
        <span class="text-xs font-medium">Virtual Xbox 360 controller</span>
        <StatusBadge v-if="!gamepadStatus.supported" tone="gray">Windows only</StatusBadge>
        <StatusBadge v-else-if="gamepadStatus.active" tone="green" dot pulse>Active</StatusBadge>
        <StatusBadge v-else-if="gamepadStatus.enabled" tone="gray" dot>On</StatusBadge>
        <StatusBadge v-else tone="gray">Off</StatusBadge>
        <span v-if="gamepadStatus.error" class="w-full text-[11px] text-amber-700 dark:text-amber-400/90">
          {{ gamepadStatus.error }}
        </span>
      </div>
      <button
        type="button"
        role="switch"
        :aria-checked="gamepadStatus.enabled"
        :aria-label="gamepadStatus.enabled ? 'Disable virtual controller' : 'Enable virtual controller'"
        :disabled="isUpdatingGamepad || !gamepadStatus.supported"
        class="inline-flex shrink-0 cursor-pointer items-center gap-2 rounded-md text-[11px] text-zinc-500 outline-none transition-opacity focus-visible:ring-2 focus-visible:ring-zinc-400/50 disabled:cursor-not-allowed disabled:opacity-40 dark:text-zinc-400"
        @click="handleGamepadToggle(!gamepadStatus.enabled)"
      >
        <span
          class="relative inline-block h-4 w-7 rounded-full transition-colors"
          :class="gamepadStatus.enabled ? 'bg-zinc-900 dark:bg-zinc-100' : 'bg-zinc-200 dark:bg-zinc-800'"
        >
          <span
            class="absolute left-0.5 top-0.5 h-3 w-3 rounded-full transition-transform"
            :class="
              gamepadStatus.enabled
                ? 'translate-x-3 bg-white dark:bg-zinc-900'
                : 'bg-white dark:bg-zinc-500'
            "
          ></span>
        </span>
        <span>{{ isUpdatingGamepad ? 'Saving…' : gamepadStatus.enabled ? 'Enabled' : 'Disabled' }}</span>
      </button>
    </div>

    <!-- Selected games -->
    <section class="py-6">
      <div class="mb-1 flex items-baseline justify-between gap-2">
        <h2 class="eyebrow">Selected games</h2>
        <span class="text-[11px] text-zinc-400 dark:text-zinc-500">{{ selectedGames.length }}</span>
      </div>

      <p v-if="selectedGames.length === 0" class="py-4 text-xs text-zinc-400 dark:text-zinc-500">
        No games yet. Search above to add one.
      </p>

      <ul v-else class="-mx-3">
        <li v-for="game in selectedGames" :key="game.id">
          <div
            role="button"
            tabindex="0"
            class="group flex cursor-pointer items-center justify-between gap-3 rounded-md px-3 py-2 outline-none transition-colors focus-visible:ring-2 focus-visible:ring-zinc-400/50"
            :class="
              selectedId === game.id
                ? 'bg-zinc-100 dark:bg-zinc-900'
                : 'hover:bg-zinc-50 dark:hover:bg-zinc-900/60'
            "
            @click="selectGame(game)"
            @keydown.enter.prevent="selectGame(game)"
            @keydown.space.prevent="selectGame(game)"
          >
            <div class="min-w-0">
              <div
                class="truncate text-sm"
                :class="
                  selectedId === game.id
                    ? 'font-medium text-zinc-900 dark:text-zinc-100'
                    : 'text-zinc-700 dark:text-zinc-300'
                "
              >
                {{ game.name }}
              </div>
              <div v-if="hasBadges(game)" class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1">
                <StatusBadge v-if="runningGameIds.has(game.id)" tone="green" dot pulse>Running</StatusBadge>
                <StatusBadge v-if="hasSteam(game)" tone="gray">Steam</StatusBadge>
                <StatusBadge v-if="manualCount(game) > 0" tone="gray">Manual</StatusBadge>
                <StatusBadge v-if="needsSetup(game)" tone="amber" dot>No executable</StatusBadge>
              </div>
            </div>
            <button
              type="button"
              class="shrink-0 cursor-pointer rounded px-1.5 py-0.5 text-[11px] text-zinc-400 transition-colors hover:text-red-500 disabled:cursor-not-allowed disabled:opacity-30 dark:text-zinc-500 dark:hover:text-red-400"
              :disabled="runningGameIds.has(game.id)"
              :title="runningGameIds.has(game.id) ? 'Stop the game before removing it' : 'Remove from list'"
              @click.stop="removeGame(game)"
            >
              Remove
            </button>
          </div>
        </li>
      </ul>
    </section>

    <GameActionsPanel :game="selectedGame" />

    <VideoQuestsPanel />
  </div>
</template>
