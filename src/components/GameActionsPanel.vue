<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { Game, GameExecutable, Platform } from '@/types';
import {
  errorMessage,
  getCurrentOS,
  isMacOS,
  isTauriRuntime,
  platformLabel,
} from '@/lib/platform';
import {
  ORIGIN_LABELS,
  collectExecutables,
  executableKey,
  getSteamEntry,
} from '@/lib/executable-utils';
import { addLog, pushToast } from '@/composables/app-state';
import { useUserConfig } from '@/composables/use-user-config';
import { useRunningProcesses } from '@/composables/use-running-processes';
import { useDiscordClient } from '@/composables/use-discord';
import AppDialog from './AppDialog.vue';
import ExecutableDialog from './ExecutableDialog.vue';
import SteamDialog from './SteamDialog.vue';
import StatusBadge from './StatusBadge.vue';

const props = defineProps<{
  game: Game | null;
}>();

const currentPlatform = getCurrentOS() as Platform;
const isMac = isMacOS();

const { config, deleteCustomExecutable, removeSteamDummy } = useUserConfig();
const { runningList, startProcess, stopProcess, isRunning } = useRunningProcesses();
const {
  discordStatus,
  isCheckingDiscord,
  isOpeningOfficialDiscord,
  refreshDiscordStatus,
  openOfficialDiscord,
} = useDiscordClient();

const exeDialogOpen = ref(false);
const editingExecutable = ref<GameExecutable | null>(null);
const steamDialogOpen = ref(false);
const pendingDeleteManual = ref<GameExecutable | null>(null);
const pendingRemoveSteam = ref(false);
const discordWarningOpen = ref(false);
const pendingPlayExecutable = ref<GameExecutable | null>(null);
const actionBusy = ref(false);
const startingKey = ref<string | null>(null);

const gameProcesses = computed(() =>
  props.game ? runningList.value.filter((process) => process.gameId === props.game?.id) : [],
);

// ---- Executable list (Discord + manual + Steam entries) -------------------

const collected = computed(() =>
  props.game ? collectExecutables(props.game, config.value, currentPlatform) : null,
);
const displayed = computed(() => {
  const result = collected.value;
  if (!result) return [];
  return result.primary.length > 0 ? result.primary : result.fallback;
});
const usingFallback = computed(
  () => Boolean(collected.value && collected.value.primary.length === 0 && collected.value.fallback.length > 0),
);
const steamEntry = computed(() => (props.game ? getSteamEntry(config.value, props.game.id) : undefined));
const steamExecutable = computed(() =>
  collected.value?.primary.find((executable) => executable.origin === 'steam'),
);
const steamRunning = computed(() =>
  props.game && steamExecutable.value ? isRunning(props.game.id, steamExecutable.value) : false,
);

function handleExecutableClick(executable: GameExecutable) {
  if (!props.game) return;
  if (isRunning(props.game.id, executable)) {
    void handleStop(executable);
  } else {
    void handlePlay(executable);
  }
}

watch(
  () => props.game?.id,
  () => {
    exeDialogOpen.value = false;
    editingExecutable.value = null;
    steamDialogOpen.value = false;
    pendingDeleteManual.value = null;
    pendingRemoveSteam.value = false;
    discordWarningOpen.value = false;
    pendingPlayExecutable.value = null;
  },
);

function openAddManual() {
  editingExecutable.value = null;
  exeDialogOpen.value = true;
}

function openEditManual(executable: GameExecutable) {
  editingExecutable.value = executable;
  exeDialogOpen.value = true;
}

// ---- Play / stop ----------------------------------------------------------

/** Checks for the official Discord client first; asks before starting without it. */
async function handlePlay(executable: GameExecutable) {
  if (!props.game) return;
  if (!isTauriRuntime()) {
    pushToast('error', 'Launching games requires the desktop app.', 5000);
    return;
  }
  if (startingKey.value) return;

  const status = await refreshDiscordStatus();
  if (!status.official_running) {
    pendingPlayExecutable.value = executable;
    discordWarningOpen.value = true;
    return;
  }
  await launchExecutable(executable);
}

async function launchExecutable(executable: GameExecutable) {
  const game = props.game;
  if (!game || startingKey.value) return;
  const key = executableKey(game.id, executable);
  startingKey.value = key;
  try {
    if (executable.origin !== 'steam') {
      // Creates or refreshes the dummy runner under games/<app_id>/...
      await invoke<string>('create_fake_game', {
        app_id: game.id,
        executable_name: executable.name,
        display_name: game.name,
      });
    }
    const info = await startProcess(game, executable);
    const officialRunning = discordStatus.value.official_running;
    const pidText = info.pid ? `, PID ${info.pid}` : '';
    if (officialRunning) {
      pushToast('success', `Started ${game.name} (${executable.name}${pidText}). Keep Discord open while the quest counts progress.`, 5000);
      addLog('info', `Official Discord client detected; dummy running for ${game.name}.`);
    } else {
      pushToast('warning', `Started ${game.name} without the official Discord app — quest progress will NOT count.`, 6500);
      addLog('warning', `Started ${game.name} (${executable.name}${pidText}) without the official Discord client.`);
    }
  } catch (error) {
    const message = errorMessage(error);
    addLog('error', `Could not launch ${game.name} (${executable.name}): ${message}`);
    pushToast('error', `Could not launch ${game.name}: ${message}`, 6500);
  } finally {
    startingKey.value = null;
  }
}

async function confirmPlayAnyway() {
  const executable = pendingPlayExecutable.value;
  discordWarningOpen.value = false;
  pendingPlayExecutable.value = null;
  if (executable) await launchExecutable(executable);
}

function cancelPlayAnyway() {
  discordWarningOpen.value = false;
  pendingPlayExecutable.value = null;
}

async function handleStop(executable: GameExecutable) {
  const game = props.game;
  if (!game) return;
  await stopProcess(executableKey(game.id, executable));
}

// ---- Manual / Steam entry removal -----------------------------------------

async function confirmDeleteManual() {
  const game = props.game;
  const target = pendingDeleteManual.value;
  if (!game || !target) return;
  actionBusy.value = true;
  try {
    await deleteCustomExecutable(game.id, target.name);
    addLog('info', `Removed manual executable "${target.name}" from ${game.name}.`);
    pushToast('success', `Removed manual executable from ${game.name}.`);
    pendingDeleteManual.value = null;
  } catch (error) {
    const message = errorMessage(error);
    addLog('error', `Could not remove manual executable: ${message}`);
    pushToast('error', `Could not remove manual executable: ${message}`, 6000);
  } finally {
    actionBusy.value = false;
  }
}

async function confirmRemoveSteam() {
  const game = props.game;
  if (!game) return;
  actionBusy.value = true;
  try {
    const warnings = await removeSteamDummy(game.id);
    if (warnings.length > 0) {
      addLog('warning', `Steam dummy cleanup for ${game.name}: ${warnings.join(' ')}`);
      pushToast('warning', `Steam dummy removed with warnings: ${warnings.join(' ')}`, 8000);
    } else {
      addLog('info', `Steam dummy removed for ${game.name}.`);
      pushToast('success', `Steam dummy removed for ${game.name}.`);
    }
  } catch (error) {
    const message = errorMessage(error);
    addLog('error', `Could not remove Steam dummy: ${message}`);
    pushToast('error', `Could not remove Steam dummy: ${message}`, 6500);
  } finally {
    actionBusy.value = false;
    pendingRemoveSteam.value = false;
  }
}
</script>

<template>
  <section class="border-t border-zinc-200 py-6 dark:border-zinc-800">
    <div class="flex items-baseline justify-between gap-3">
      <h2 class="eyebrow">Game actions</h2>
      <span v-if="game" class="truncate font-mono text-[11px] text-zinc-400 dark:text-zinc-500">
        {{ platformLabel(currentPlatform) }} · {{ game.id }}
      </span>
    </div>

    <p v-if="!game" class="mt-3 text-xs text-zinc-400 dark:text-zinc-500">
      Select a game to configure and launch it.
    </p>

    <div v-else class="mt-3 space-y-6">
      <!-- Game identity -->
      <div>
        <h3 class="text-base font-medium tracking-tight text-zinc-900 dark:text-zinc-100">
          {{ game.name }}
        </h3>
        <p
          v-if="game.aliases && game.aliases.length > 0"
          class="mt-0.5 truncate text-[11px] text-zinc-400 dark:text-zinc-500"
        >
          {{ game.aliases.join(', ') }}
        </p>
      </div>

      <!-- Official Discord client status -->
      <div>
        <div class="flex flex-wrap items-center justify-between gap-2">
          <StatusBadge
            :tone="discordStatus.official_running ? 'green' : 'amber'"
            dot
            :pulse="discordStatus.official_running"
          >
            {{ discordStatus.official_running ? 'Official Discord running' : 'Official Discord not detected' }}
          </StatusBadge>
          <div class="flex items-center gap-1">
            <button
              v-if="!discordStatus.official_running"
              type="button"
              class="btn btn-outline"
              :disabled="isOpeningOfficialDiscord"
              @click="openOfficialDiscord()"
            >
              {{ isOpeningOfficialDiscord ? 'Opening…' : 'Open official Discord' }}
            </button>
            <button
              type="button"
              class="btn btn-ghost"
              :disabled="isCheckingDiscord"
              @click="refreshDiscordStatus()"
            >
              {{ isCheckingDiscord ? 'Checking…' : 'Recheck' }}
            </button>
          </div>
        </div>
        <p
          v-if="!discordStatus.official_running"
          class="mt-2 text-[11px] leading-relaxed text-zinc-500 dark:text-zinc-400"
        >
          Play quests only count in the official desktop app (Stable, PTB or Canary) while it is open and logged in.
          <template v-if="discordStatus.other_clients.length > 0">
            Detected instead: <span class="font-mono">{{ discordStatus.other_clients.join(', ') }}</span>.
          </template>
        </p>
        <p v-if="discordStatus.error" class="mt-1 text-[11px] text-zinc-400 dark:text-zinc-500">
          {{ discordStatus.error }}
        </p>
      </div>

      <!-- Executables -->
      <div>
        <h3 class="eyebrow mb-2">Executables</h3>

        <p v-if="isMac" class="mb-2 text-[11px] text-zinc-500 dark:text-zinc-400">
          A small dummy window opens while playing; macOS usually only detects apps with a visible window.
        </p>

        <p
          v-if="usingFallback"
          class="mb-2 border-l-2 border-zinc-300 pl-2.5 text-[11px] leading-relaxed text-zinc-500 dark:border-zinc-700 dark:text-zinc-400"
        >
          No {{ platformLabel(currentPlatform) }} executable is registered. These work by creating a dummy runner
          with the same name.
        </p>

        <p
          v-if="displayed.length === 0"
          class="border-l-2 border-amber-400 pl-2.5 text-[11px] leading-relaxed text-amber-700 dark:border-amber-500/60 dark:text-amber-400/90"
        >
          No executable registered for {{ platformLabel(currentPlatform) }}. Add a manual executable or use Steam
          setup.
        </p>

        <ul
          v-else
          class="divide-y divide-zinc-100 border-y border-zinc-100 dark:divide-zinc-800/80 dark:border-zinc-800/80"
        >
          <li
            v-for="executable in displayed"
            :key="`${executable.origin}|${executable.name}`"
            class="flex items-center justify-between gap-3 py-2"
          >
            <div class="min-w-0">
              <div
                class="truncate font-mono text-xs text-zinc-800 dark:text-zinc-200"
                :title="executable.name"
              >
                {{ executable.name }}
              </div>
              <div class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-zinc-400 dark:text-zinc-500">
                <span
                  v-if="isRunning(game.id, executable)"
                  class="inline-flex items-center gap-1 text-zinc-600 dark:text-zinc-300"
                >
                  <span class="inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-500"></span>
                  Running
                </span>
                <span>{{ executable.origin === 'discord' ? executable.os : ORIGIN_LABELS[executable.origin] }}</span>
                <span v-if="executable.is_launcher && executable.origin === 'discord'">Launcher</span>
                <span v-if="executable.label" class="truncate">{{ executable.label }}</span>
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-0.5">
              <template v-if="executable.origin === 'manual'">
                <button
                  type="button"
                  class="btn btn-ghost"
                  :disabled="isRunning(game.id, executable)"
                  title="Edit manual executable"
                  @click="openEditManual(executable)"
                >
                  Edit
                </button>
                <button
                  type="button"
                  class="btn btn-danger"
                  :disabled="isRunning(game.id, executable)"
                  title="Remove manual executable"
                  @click="pendingDeleteManual = executable"
                >
                  Delete
                </button>
              </template>
              <button
                type="button"
                class="btn ml-1"
                :class="isRunning(game.id, executable) ? 'btn-outline' : 'btn-primary'"
                @click="handleExecutableClick(executable)"
              >
                {{ isRunning(game.id, executable) ? 'Stop' : 'Play' }}
              </button>
            </div>
          </li>
        </ul>

        <div
          v-if="steamEntry"
          class="mt-3 flex flex-wrap items-center justify-between gap-x-4 gap-y-1 text-[11px] text-zinc-500 dark:text-zinc-400"
        >
          <span class="min-w-0 break-all">
            Steam dummy · AppID {{ steamEntry.steam_app_id }} ·
            <span class="font-mono">{{ steamEntry.game_dir }}</span>
          </span>
          <button
            type="button"
            class="btn btn-danger"
            :disabled="steamRunning"
            :title="steamRunning ? 'Stop the Steam dummy before removing it' : undefined"
            @click="pendingRemoveSteam = true"
          >
            Remove
          </button>
        </div>

        <div class="mt-3 flex flex-wrap items-center gap-2">
          <button type="button" class="btn btn-outline" @click="openAddManual">
            + Manual executable
          </button>
          <button
            type="button"
            class="btn btn-outline"
            :disabled="Boolean(steamEntry)"
            :title="steamEntry ? 'Remove the current Steam dummy first' : undefined"
            @click="steamDialogOpen = true"
          >
            Steam setup
          </button>
        </div>
      </div>

      <!-- Status -->
      <div>
        <h3 class="eyebrow mb-2">Status</h3>
        <p v-if="gameProcesses.length === 0" class="text-xs text-zinc-400 dark:text-zinc-500">
          Not running
        </p>
        <ul v-else class="space-y-1.5">
          <li
            v-for="process in gameProcesses"
            :key="process.key"
            class="flex items-center gap-2 text-xs text-zinc-600 dark:text-zinc-300"
          >
            <span class="inline-block h-1.5 w-1.5 shrink-0 animate-pulse rounded-full bg-emerald-500"></span>
            <span class="truncate">{{ process.executableName }}</span>
            <span class="font-mono text-[11px] text-zinc-400 dark:text-zinc-500">
              {{ ORIGIN_LABELS[process.origin] }}{{ process.pid ? ` · PID ${process.pid}` : '' }}
            </span>
          </li>
        </ul>
        <p class="mt-2 text-[11px] leading-relaxed text-zinc-400 dark:text-zinc-500">
          Keep the dummy running while the quest counts. If Discord shows nothing, check Activity Privacy and
          Registered Games. Use at your own risk.
        </p>
      </div>
    </div>

    <!-- Dialogs -->
    <ExecutableDialog
      :open="exeDialogOpen"
      :game="game"
      :platform="currentPlatform"
      :editing="editingExecutable"
      @close="exeDialogOpen = false"
      @saved="editingExecutable = null"
    />

    <SteamDialog
      :open="steamDialogOpen"
      :game="game"
      :platform="currentPlatform"
      @close="steamDialogOpen = false"
    />

    <AppDialog
      :open="discordWarningOpen"
      title="Start without official Discord?"
      confirm-label="Start anyway"
      cancel-label="Cancel"
      danger
      actions
      @close="cancelPlayAnyway"
      @confirm="confirmPlayAnyway"
    >
      <div class="space-y-3 text-xs leading-relaxed text-zinc-500 dark:text-zinc-400">
        <p>
          The dummy for <span class="font-medium text-zinc-900 dark:text-zinc-100">{{ game?.name }}</span> can start,
          but <span class="font-medium text-zinc-900 dark:text-zinc-100">quest progress will not count</span> without
          the official Discord desktop app open and logged in.
        </p>
        <p v-if="discordStatus.other_clients.length > 0">
          Detected instead: <span class="font-mono">{{ discordStatus.other_clients.join(', ') }}</span>.
        </p>
        <button
          type="button"
          class="btn btn-outline"
          :disabled="isOpeningOfficialDiscord"
          @click="openOfficialDiscord()"
        >
          {{ isOpeningOfficialDiscord ? 'Opening…' : 'Open official Discord' }}
        </button>
        <p class="text-[11px] text-zinc-400 dark:text-zinc-500">
          Log in, keep it open, then press Play again. Starting anyway is only useful for testing the dummy.
        </p>
      </div>
    </AppDialog>

    <AppDialog
      :open="Boolean(pendingDeleteManual)"
      title="Remove manual executable"
      confirm-label="Remove"
      danger
      actions
      :busy="actionBusy"
      @close="pendingDeleteManual = null"
      @confirm="confirmDeleteManual"
    >
      <div class="space-y-2 text-xs leading-relaxed text-zinc-500 dark:text-zinc-400">
        <p>
          Remove <span class="break-all font-mono text-zinc-900 dark:text-zinc-100">{{ pendingDeleteManual?.name }}</span>
          <template v-if="pendingDeleteManual?.label"> ({{ pendingDeleteManual.label }})</template>
          from <span class="font-medium text-zinc-900 dark:text-zinc-100">{{ game?.name }}</span>?
        </p>
        <p class="text-[11px] text-zinc-400 dark:text-zinc-500">
          Only the saved config entry is removed. Dummy files already on disk stay.
        </p>
      </div>
    </AppDialog>

    <AppDialog
      :open="pendingRemoveSteam"
      title="Remove Steam dummy"
      confirm-label="Remove from Steam"
      danger
      actions
      :busy="actionBusy"
      @close="pendingRemoveSteam = false"
      @confirm="confirmRemoveSteam"
    >
      <div class="space-y-2 text-xs leading-relaxed text-zinc-500 dark:text-zinc-400">
        <p>
          Deletes the generated <span class="font-mono">appmanifest_*.acf</span> and dummy runner for
          <span class="font-medium text-zinc-900 dark:text-zinc-100">{{ game?.name }}</span>.
        </p>
        <p class="text-[11px] text-zinc-400 dark:text-zinc-500">
          Real game files are never touched. Any other files found in the folder are kept and reported as a warning.
        </p>
      </div>
    </AppDialog>
  </section>
</template>
