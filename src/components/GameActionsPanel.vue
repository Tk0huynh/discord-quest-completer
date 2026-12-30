<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { Game, GameExecutable, Platform } from '@/types/types';
import { getCurrentOS, platformLabel } from '@/constants/constants';
import { executableKey, ORIGIN_LABELS } from '@/lib/executable-utils';
import { errorMessage, isTauriRuntime } from '@/lib/runtime';
import { addLog } from '@/composables/app-state';
import { pushToast } from '@/composables/use-toasts';
import { useUserConfig } from '@/composables/use-user-config';
import { useRunningProcesses } from '@/composables/use-running-processes';
import { useDiscordClient } from '@/composables/use-discord-client';
import GameExecutables from './GameExecutables.vue';
import ExecutableDialog from './ExecutableDialog.vue';
import SteamDialog from './SteamDialog.vue';
import ConfirmDialog from './ConfirmDialog.vue';
import StatusBadge from './StatusBadge.vue';
import IconVerified from './IconVerified.vue';

const props = defineProps<{
  game: Game | null;
}>();

const currentPlatform = getCurrentOS() as Platform;

const { deleteCustomExecutable, removeSteamDummy } = useUserConfig();
const { runningList, startProcess, stopProcess } = useRunningProcesses();
const { discordStatus, isCheckingDiscord, refreshDiscordStatus } = useDiscordClient();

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
  <div class="self-start rounded-lg bg-white p-4 shadow md:sticky md:top-4 dark:bg-gray-800">
    <h2 class="mb-4 text-xl font-bold text-gray-900 dark:text-white">Game actions</h2>

    <p v-if="!game" class="text-sm text-gray-500 dark:text-gray-400">
      Select a game from the list to configure executables and launch it.
    </p>

    <div v-else class="space-y-4">
      <!-- Game identity -->
      <div class="rounded-lg bg-gray-50 px-3 py-2.5 text-sm dark:bg-gray-900/60">
        <div class="flex items-center gap-1.5">
          <span class="font-semibold text-gray-800 dark:text-white">{{ game.name }}</span>
          <IconVerified class="h-4 w-4 shrink-0 text-indigo-500 dark:text-indigo-400" />
        </div>
        <div class="mt-1.5 flex flex-wrap items-center gap-1.5 text-xs text-gray-500 dark:text-gray-400">
          <span class="font-mono">App ID {{ game.id }}</span>
          <StatusBadge tone="gray">{{ platformLabel(currentPlatform) }}</StatusBadge>
        </div>
        <div v-if="game.aliases && game.aliases.length > 0" class="mt-2 text-xs text-gray-500 dark:text-gray-400">
          <span class="text-gray-400 dark:text-gray-500">Aliases:</span>
          <span class="font-mono">{{ game.aliases.join(', ') }}</span>
        </div>
      </div>

      <!-- Official Discord client status -->
      <section
        class="rounded-lg border px-3 py-2.5"
        :class="
          discordStatus.official_running
            ? 'border-emerald-200 bg-emerald-50/60 dark:border-emerald-500/30 dark:bg-emerald-500/10'
            : 'border-amber-300 bg-amber-50/70 dark:border-amber-500/40 dark:bg-amber-500/10'
        "
      >
        <div class="flex items-center justify-between gap-2">
          <StatusBadge
            :tone="discordStatus.official_running ? 'green' : 'amber'"
            dot
            :pulse="discordStatus.official_running"
          >
            {{ discordStatus.official_running ? 'Official Discord detected' : 'Official Discord not detected' }}
          </StatusBadge>
          <button
            type="button"
            class="rounded px-2 py-0.5 text-[11px] font-medium text-gray-600 transition-colors hover:bg-white/70 disabled:cursor-not-allowed disabled:opacity-50 dark:text-gray-300 dark:hover:bg-gray-700/60"
            :disabled="isCheckingDiscord"
            @click="refreshDiscordStatus()"
          >
            {{ isCheckingDiscord ? 'Checking…' : 'Recheck' }}
          </button>
        </div>
        <p
          v-if="!discordStatus.official_running"
          class="mt-2 text-xs leading-relaxed text-amber-800 dark:text-amber-200"
        >
          Play quests only count progress in the <strong>official Discord desktop app</strong> (Stable, PTB or Canary)
          while it is open and logged in.
          <template v-if="discordStatus.other_clients.length > 0">
            Detected instead: <span class="font-mono">{{ discordStatus.other_clients.join(', ') }}</span>. Legcord,
            Vesktop and browser clients can show Rich Presence, but Discord does not credit quests from them.
          </template>
          <template v-else> Legcord, Vesktop and browser clients do not credit quests.</template>
        </p>
        <p v-else class="mt-2 text-xs leading-relaxed text-emerald-800 dark:text-emerald-200">
          Keep Discord open and logged in while the dummy runs. Progress appears on your Discord profile / Quests
          page after a short delay.
        </p>
        <p v-if="discordStatus.error" class="mt-1.5 text-[11px] text-gray-500 dark:text-gray-400">
          Detection note: {{ discordStatus.error }}
        </p>
      </section>

      <!-- Executables -->
      <section>
        <h3 class="mb-2 text-sm font-semibold text-gray-800 dark:text-gray-100">Executables</h3>
        <GameExecutables
          :game="game"
          @play="handlePlay"
          @stop="handleStop"
          @add-manual="openAddManual"
          @edit-manual="openEditManual"
          @delete-manual="pendingDeleteManual = $event"
          @open-steam="steamDialogOpen = true"
          @remove-steam="pendingRemoveSteam = true"
        />
      </section>

      <div class="border-t border-gray-200 dark:border-gray-700"></div>

      <!-- Status -->
      <section>
        <h3 class="mb-1.5 text-sm font-semibold text-gray-800 dark:text-gray-100">Status</h3>
        <p class="mb-2 text-xs leading-relaxed text-gray-500 dark:text-gray-400">
          The dummy process must stay running while the quest counts progress. If Discord does not show you as
          playing, check <span class="font-medium">Activity Privacy</span> and
          <span class="font-medium">Registered Games</span> in Discord. Discord may warn or limit quests for
          automation tools — use at your own risk.
        </p>
        <div v-if="gameProcesses.length === 0" class="text-sm text-gray-500 dark:text-gray-400">
          Not playing this game.
        </div>
        <ul v-else class="space-y-1.5">
          <li
            v-for="process in gameProcesses"
            :key="process.key"
            class="flex items-center gap-2 text-sm text-gray-600 dark:text-gray-300"
          >
            <span class="inline-block h-2 w-2 shrink-0 animate-pulse rounded-full bg-emerald-500"></span>
            <span class="truncate">
              Running <span class="font-medium text-emerald-600 dark:text-emerald-400">{{ process.executableName }}</span>
              <span class="text-xs text-gray-400">({{ ORIGIN_LABELS[process.origin] }}{{ process.pid ? ` · PID ${process.pid}` : '' }})</span>
            </span>
          </li>
        </ul>
      </section>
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

    <ConfirmDialog
      :open="discordWarningOpen"
      title="Official Discord app not detected"
      confirm-label="Start anyway"
      cancel-label="Cancel"
      danger
      @close="cancelPlayAnyway"
      @confirm="confirmPlayAnyway"
    >
      <p>
        The dummy for <span class="font-medium">{{ game?.name }}</span> can still start, but
        <strong>quest progress will not count</strong> without the official Discord desktop app (Stable, PTB or
        Canary) open and logged in.
      </p>
      <p v-if="discordStatus.other_clients.length > 0">
        Detected instead: <span class="font-mono">{{ discordStatus.other_clients.join(', ') }}</span>. These clients
        can show Rich Presence, but Discord does not credit play quests from them.
      </p>
      <p class="text-xs text-gray-500 dark:text-gray-400">
        Install or open the official Discord app, log in, then press Play again. Starting anyway is only useful for
        testing the dummy process.
      </p>
    </ConfirmDialog>

    <ConfirmDialog
      :open="Boolean(pendingDeleteManual)"
      title="Remove manual executable"
      confirm-label="Remove"
      danger
      :busy="actionBusy"
      @close="pendingDeleteManual = null"
      @confirm="confirmDeleteManual"
    >
      <p>
        Remove <span class="break-all font-mono">{{ pendingDeleteManual?.name }}</span>
        <template v-if="pendingDeleteManual?.label"> ({{ pendingDeleteManual.label }})</template>
        from <span class="font-medium">{{ game?.name }}</span>?
      </p>
      <p class="text-xs text-gray-500 dark:text-gray-400">
        Only the saved configuration entry is removed. Dummy files already created in the game folder stay on disk.
      </p>
    </ConfirmDialog>

    <ConfirmDialog
      :open="pendingRemoveSteam"
      title="Remove Steam dummy"
      confirm-label="Remove from Steam"
      danger
      :busy="actionBusy"
      @close="pendingRemoveSteam = false"
      @confirm="confirmRemoveSteam"
    >
      <p>
        This deletes the generated <span class="font-mono">appmanifest_*.acf</span> and the dummy runner this app
        created for <span class="font-medium">{{ game?.name }}</span>.
      </p>
      <p class="text-xs text-gray-500 dark:text-gray-400">
        Real game files are never touched. If the folder contains anything else (for example a real game), it is
        kept and reported as a warning.
      </p>
    </ConfirmDialog>
  </div>
</template>
