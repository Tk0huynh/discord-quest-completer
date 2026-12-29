<script setup lang="ts">
import { computed } from 'vue';
import type { Game } from '@/types/types';
import { getCurrentOS } from '@/constants/constants';
import { collectExecutables } from '@/lib/executable-utils';
import { useUserConfig } from '@/composables/use-user-config';
import { useRunningProcesses } from '@/composables/use-running-processes';
import IconVerified from './IconVerified.vue';
import StatusBadge from './StatusBadge.vue';

const props = defineProps<{
  games: Game[];
  selectedId: string | null;
}>();

const emit = defineEmits<{
  select: [game: Game];
  remove: [game: Game];
}>();

const currentPlatform = getCurrentOS();
const { config } = useUserConfig();
const { runningList } = useRunningProcesses();

const runningGameIds = computed(() => new Set(runningList.value.map((process) => process.gameId)));

function isGameRunning(gameId: string): boolean {
  return runningGameIds.value.has(gameId);
}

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
  const collected = collectExecutables(game, config.value, currentPlatform);
  return collected.primary.length === 0;
}

function isSelected(game: Game): boolean {
  return props.selectedId === game.id;
}
</script>

<template>
  <div class="rounded-lg bg-white p-4 shadow dark:bg-gray-800">
    <div class="mb-3 flex items-center justify-between gap-2">
      <h2 class="text-lg font-bold text-gray-900 dark:text-white">Selected games</h2>
      <span class="text-xs text-gray-500 dark:text-gray-400">
        {{ games.length }} {{ games.length === 1 ? 'game' : 'games' }}
      </span>
    </div>

    <div
      v-if="games.length === 0"
      class="rounded-lg border border-dashed border-gray-300 py-10 text-center text-sm text-gray-500 dark:border-gray-600 dark:text-gray-400"
    >
      No games selected yet.<br />
      Search above and add a game to get started.
    </div>

    <ul v-else class="space-y-2">
      <li v-for="game in games" :key="game.id">
        <div
          role="button"
          tabindex="0"
          class="cursor-pointer rounded-lg border p-3 transition-all duration-150 ease-in-out"
          :class="
            isSelected(game)
              ? 'border-indigo-400 bg-indigo-50/50 ring-1 ring-indigo-400/40 dark:border-indigo-500/60 dark:bg-indigo-500/10'
              : 'border-gray-200 hover:bg-gray-50 dark:border-gray-700 dark:hover:bg-gray-700/40'
          "
          @click="emit('select', game)"
          @keydown.enter.prevent="emit('select', game)"
          @keydown.space.prevent="emit('select', game)"
        >
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0">
              <div class="flex items-center gap-1.5">
                <span class="truncate font-medium text-gray-800 dark:text-white">{{ game.name }}</span>
                <IconVerified class="h-4 w-4 shrink-0 text-indigo-500 dark:text-indigo-400" />
              </div>
              <div class="mt-1.5 flex flex-wrap items-center gap-1.5">
                <StatusBadge v-if="isGameRunning(game.id)" tone="green" dot pulse>Running</StatusBadge>
                <StatusBadge v-if="hasSteam(game)" tone="indigo">Steam</StatusBadge>
                <StatusBadge v-if="manualCount(game) > 0" tone="blue">Manual</StatusBadge>
                <StatusBadge v-if="needsSetup(game)" tone="amber">No executable</StatusBadge>
              </div>
            </div>
            <button
              type="button"
              class="shrink-0 rounded px-1.5 py-0.5 text-xs text-red-400 transition-colors hover:bg-red-50 hover:text-red-600 disabled:cursor-not-allowed disabled:opacity-40 dark:hover:bg-red-500/10"
              :disabled="isGameRunning(game.id)"
              :title="isGameRunning(game.id) ? 'Stop the game before removing it' : 'Remove from list'"
              @click.stop="emit('remove', game)"
            >
              Remove
            </button>
          </div>
        </div>
      </li>
    </ul>
  </div>
</template>
