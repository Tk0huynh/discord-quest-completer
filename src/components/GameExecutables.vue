<script setup lang="ts">
import { computed } from 'vue';
import type { Game, GameExecutable, Platform } from '@/types/types';
import { getCurrentOS, isMacOS, platformLabel } from '@/constants/constants';
import {
  ORIGIN_LABELS,
  collectExecutables,
  displaySegments,
  getSteamEntry,
} from '@/lib/executable-utils';
import { useUserConfig } from '@/composables/use-user-config';
import { useRunningProcesses } from '@/composables/use-running-processes';
import StatusBadge from './StatusBadge.vue';

const props = defineProps<{
  game: Game;
}>();

const emit = defineEmits<{
  play: [executable: GameExecutable];
  stop: [executable: GameExecutable];
  addManual: [];
  editManual: [executable: GameExecutable];
  deleteManual: [executable: GameExecutable];
  openSteam: [];
  removeSteam: [];
}>();

const currentPlatform = getCurrentOS() as Platform;
const isMac = isMacOS();

const { config } = useUserConfig();
const { isRunning } = useRunningProcesses();

const collected = computed(() => collectExecutables(props.game, config.value, currentPlatform));
const displayed = computed(() =>
  collected.value.primary.length > 0 ? collected.value.primary : collected.value.fallback,
);
const usingFallback = computed(
  () => collected.value.primary.length === 0 && collected.value.fallback.length > 0,
);
const steamEntry = computed(() => getSteamEntry(config.value, props.game.id));
const steamExecutable = computed(() =>
  collected.value.primary.find((executable) => executable.origin === 'steam'),
);
const steamRunning = computed(() =>
  steamExecutable.value ? isRunning(props.game.id, steamExecutable.value) : false,
);

function handleLaunch(executable: GameExecutable) {
  if (isRunning(props.game.id, executable)) {
    emit('stop', executable);
  } else {
    emit('play', executable);
  }
}
</script>

<template>
  <div class="text-sm text-gray-600 dark:text-gray-300">
    <p
      v-if="isMac"
      class="mb-3 rounded-lg bg-gray-50 px-3 py-2 text-xs text-gray-500 dark:bg-gray-900/60 dark:text-gray-400"
    >
      A small dummy window opens while playing. Discord on macOS usually only detects apps with a visible window.
    </p>

    <p
      v-if="usingFallback"
      class="mb-3 rounded-lg border border-amber-300 bg-amber-50 px-3 py-2 text-xs leading-relaxed text-amber-800 dark:border-amber-500/40 dark:bg-amber-500/10 dark:text-amber-200"
    >
      Discord has no executable registered for <span class="font-medium">{{ platformLabel(currentPlatform) }}</span>.
      The executables below are for other platforms; launching still works by creating a dummy runner with that name.
    </p>

    <p
      v-if="displayed.length === 0"
      class="rounded-lg border border-dashed border-amber-300 bg-amber-50/60 px-3 py-3 text-xs leading-relaxed text-amber-800 dark:border-amber-500/40 dark:bg-amber-500/10 dark:text-amber-200"
    >
      Discord has not registered any launchable executable for this game on
      <span class="font-medium">{{ platformLabel(currentPlatform) }}</span>.
      Add a manual executable name or use Steam setup below to create the dummy runner anyway.
    </p>

    <div v-else class="space-y-2">
      <div
        v-for="executable in displayed"
        :key="`${executable.origin}|${executable.name}`"
        class="rounded-lg border border-gray-200 p-2.5 dark:border-gray-700"
      >
        <div class="flex items-center gap-2">
          <div class="flex min-w-0 flex-1 flex-col gap-1.5">
            <div class="flex flex-wrap items-center gap-1.5">
              <span
                v-if="executable.origin === 'discord'"
                class="rounded-full bg-gray-200 px-2 py-0.5 text-[11px] font-medium leading-tight text-gray-600 dark:bg-gray-700 dark:text-gray-300"
              >
                {{ executable.os }}
              </span>
              <StatusBadge v-else :tone="executable.origin === 'steam' ? 'indigo' : 'blue'">
                {{ ORIGIN_LABELS[executable.origin] }}
              </StatusBadge>
              <StatusBadge v-if="executable.is_launcher && executable.origin === 'discord'" tone="gray">
                Launcher
              </StatusBadge>
              <StatusBadge v-if="isRunning(game.id, executable)" tone="green" dot pulse>Running</StatusBadge>
              <span
                v-if="executable.label"
                class="truncate text-[11px] text-gray-500 dark:text-gray-400"
                :title="executable.label"
              >
                {{ executable.label }}
              </span>
            </div>

            <!-- Path segments fade when too long -->
            <div class="relative overflow-hidden">
              <div class="scrollbar-none fade-right flex max-w-full flex-nowrap overflow-x-auto pr-4">
                <div
                  v-for="(section, i) in displaySegments(executable.name)"
                  :key="i"
                  class="mr-1 whitespace-nowrap rounded-md border border-gray-300 px-2 py-0.5 text-center text-xs dark:border-gray-700"
                >
                  {{ section }}
                </div>
              </div>
            </div>
          </div>

          <div class="flex shrink-0 items-center gap-1">
            <template v-if="executable.origin === 'manual'">
              <button
                type="button"
                class="rounded-md px-1.5 py-1 text-xs text-gray-500 transition-colors hover:bg-gray-100 hover:text-gray-700 disabled:cursor-not-allowed disabled:opacity-40 dark:text-gray-400 dark:hover:bg-gray-700 dark:hover:text-gray-200"
                :disabled="isRunning(game.id, executable)"
                title="Edit manual executable"
                @click="emit('editManual', executable)"
              >
                Edit
              </button>
              <button
                type="button"
                class="rounded-md px-1.5 py-1 text-xs text-red-400 transition-colors hover:bg-red-50 hover:text-red-600 disabled:cursor-not-allowed disabled:opacity-40 dark:hover:bg-red-500/10"
                :disabled="isRunning(game.id, executable)"
                title="Remove manual executable"
                @click="emit('deleteManual', executable)"
              >
                Delete
              </button>
            </template>
            <button
              type="button"
              class="min-w-[4.5rem] rounded-md px-3 py-1.5 text-sm font-medium text-white transition-colors"
              :class="
                isRunning(game.id, executable)
                  ? 'bg-red-500 hover:bg-red-600'
                  : 'bg-blue-500 hover:bg-blue-600'
              "
              @click="handleLaunch(executable)"
            >
              {{ isRunning(game.id, executable) ? 'Stop' : 'Play' }}
            </button>
          </div>
        </div>
      </div>
    </div>

    <div
      v-if="steamEntry"
      class="mt-3 rounded-lg border border-indigo-200 bg-indigo-50/60 p-3 text-xs dark:border-indigo-500/30 dark:bg-indigo-500/10"
    >
      <div class="flex items-center justify-between gap-2">
        <p class="font-semibold text-indigo-800 dark:text-indigo-200">
          Steam dummy · AppID {{ steamEntry.steam_app_id }}
        </p>
        <button
          type="button"
          class="shrink-0 rounded-md border border-red-300 px-2 py-1 text-[11px] text-red-600 transition-colors hover:bg-red-50 disabled:cursor-not-allowed disabled:opacity-40 dark:border-red-500/40 dark:text-red-300 dark:hover:bg-red-500/10"
          :disabled="steamRunning"
          :title="steamRunning ? 'Stop the Steam dummy before removing it' : 'Delete the generated manifest and dummy runner'"
          @click="emit('removeSteam')"
        >
          Remove Steam dummy
        </button>
      </div>
      <div class="mt-2 space-y-1 break-all text-gray-600 dark:text-gray-300">
        <div><span class="text-gray-400">Manifest:</span> <span class="font-mono">{{ steamEntry.acf_path }}</span></div>
        <div><span class="text-gray-400">Executable:</span> <span class="font-mono">{{ steamEntry.executable_path }}</span></div>
      </div>
    </div>

    <div class="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2">
      <button
        type="button"
        class="flex flex-col items-start rounded-lg border border-gray-200 px-3 py-2 text-left transition-colors hover:border-indigo-300 hover:bg-indigo-50/50 dark:border-gray-700 dark:hover:border-indigo-500/50 dark:hover:bg-indigo-500/10"
        @click="emit('addManual')"
      >
        <span class="text-sm font-medium text-gray-800 dark:text-gray-100">+ Manual executable</span>
        <span class="mt-0.5 text-[11px] leading-snug text-gray-500 dark:text-gray-400">
          Know the exe name? Create the dummy without waiting for Discord's list.
        </span>
      </button>
      <button
        type="button"
        class="flex flex-col items-start rounded-lg border border-gray-200 px-3 py-2 text-left transition-colors hover:border-indigo-300 hover:bg-indigo-50/50 disabled:cursor-not-allowed disabled:opacity-50 disabled:hover:border-gray-200 disabled:hover:bg-transparent dark:border-gray-700 dark:hover:border-indigo-500/50 dark:hover:bg-indigo-500/10 dark:disabled:hover:border-gray-700"
        :disabled="Boolean(steamEntry)"
        @click="emit('openSteam')"
      >
        <span class="text-sm font-medium text-gray-800 dark:text-gray-100">Steam setup (opt-in)</span>
        <span class="mt-0.5 text-[11px] leading-snug text-gray-500 dark:text-gray-400">
          {{
            steamEntry
              ? 'Already configured — remove the current dummy first.'
              : 'Make Discord detect the game through a Steam library. Safety checks included.'
          }}
        </span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.fade-right {
  -webkit-mask-image: linear-gradient(to right, black 85%, transparent 100%);
  mask-image: linear-gradient(to right, black 85%, transparent 100%);
}

.scrollbar-none {
  scrollbar-width: none;
  -ms-overflow-style: none;
}

.scrollbar-none::-webkit-scrollbar {
  display: none;
}
</style>
