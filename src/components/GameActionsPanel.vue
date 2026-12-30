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
  displaySegments,
  executableKey,
  getSteamEntry,
} from '@/lib/executable-utils';
import { addLog, pushToast } from '@/composables/app-state';
import { useUserConfig } from '@/composables/use-user-config';
import { useRunningProcesses } from '@/composables/use-running-processes';
import { useDiscordClient } from '@/composables/use-discord';
import AppDialog from './AppDialog.vue';
import AppIcon from './AppIcon.vue';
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
          <AppIcon name="verified" class="h-4 w-4 shrink-0 text-indigo-500 dark:text-indigo-400" />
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
        <div v-if="!discordStatus.official_running" class="mt-2.5 flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="rounded-lg bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-indigo-700 disabled:cursor-not-allowed disabled:opacity-60"
            :disabled="isOpeningOfficialDiscord"
            @click="openOfficialDiscord()"
          >
            {{ isOpeningOfficialDiscord ? 'Opening…' : 'Open official Discord' }}
          </button>
          <span class="text-[11px] leading-snug text-amber-700/90 dark:text-amber-300/90">
            Starts the official app if installed, otherwise opens discord.com/download. It can run alongside Legcord
            or Vesktop.
          </span>
        </div>
        <p v-if="discordStatus.error" class="mt-1.5 text-[11px] text-gray-500 dark:text-gray-400">
          Detection note: {{ discordStatus.error }}
        </p>
      </section>

      <!-- Executables -->
      <section>
        <h3 class="mb-2 text-sm font-semibold text-gray-800 dark:text-gray-100">Executables</h3>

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
                      @click="openEditManual(executable)"
                    >
                      Edit
                    </button>
                    <button
                      type="button"
                      class="rounded-md px-1.5 py-1 text-xs text-red-400 transition-colors hover:bg-red-50 hover:text-red-600 disabled:cursor-not-allowed disabled:opacity-40 dark:hover:bg-red-500/10"
                      :disabled="isRunning(game.id, executable)"
                      title="Remove manual executable"
                      @click="pendingDeleteManual = executable"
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
                    @click="handleExecutableClick(executable)"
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
                @click="pendingRemoveSteam = true"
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
              @click="openAddManual"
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
              @click="steamDialogOpen = true"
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

    <AppDialog
      :open="discordWarningOpen"
      title="Official Discord app not detected"
      confirm-label="Start anyway"
      cancel-label="Cancel"
      danger
      actions
      @close="cancelPlayAnyway"
      @confirm="confirmPlayAnyway"
    >
      <div class="space-y-2 leading-relaxed text-gray-600 dark:text-gray-300">
        <p>
          The dummy for <span class="font-medium">{{ game?.name }}</span> can still start, but
          <strong>quest progress will not count</strong> without the official Discord desktop app (Stable, PTB or
          Canary) open and logged in.
        </p>
        <p v-if="discordStatus.other_clients.length > 0">
          Detected instead: <span class="font-mono">{{ discordStatus.other_clients.join(', ') }}</span>. These clients
          can show Rich Presence, but Discord does not credit play quests from them.
        </p>
        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="rounded-lg border border-indigo-300 px-3 py-1.5 text-xs font-medium text-indigo-700 transition-colors hover:bg-indigo-50 disabled:cursor-not-allowed disabled:opacity-60 dark:border-indigo-500/50 dark:text-indigo-300 dark:hover:bg-indigo-500/10"
            :disabled="isOpeningOfficialDiscord"
            @click="openOfficialDiscord()"
          >
            {{ isOpeningOfficialDiscord ? 'Opening…' : 'Open official Discord' }}
          </button>
          <span class="text-[11px] text-gray-500 dark:text-gray-400">
            Opens the app if installed, otherwise the download page.
          </span>
        </div>
        <p class="text-xs text-gray-500 dark:text-gray-400">
          Log in to the official Discord app, keep it open (it can run next to Legcord/Vesktop), then press Play
          again. Starting anyway is only useful for testing the dummy process.
        </p>
      </div>
    </AppDialog>

    <AppDialog
      :open="Boolean(pendingDeleteManual)"
      title="Remove manual executable"
      max-width="max-w-md"
      confirm-label="Remove"
      danger
      actions
      :busy="actionBusy"
      @close="pendingDeleteManual = null"
      @confirm="confirmDeleteManual"
    >
      <div class="space-y-2 leading-relaxed text-gray-600 dark:text-gray-300">
        <p>
          Remove <span class="break-all font-mono">{{ pendingDeleteManual?.name }}</span>
          <template v-if="pendingDeleteManual?.label"> ({{ pendingDeleteManual.label }})</template>
          from <span class="font-medium">{{ game?.name }}</span>?
        </p>
        <p class="text-xs text-gray-500 dark:text-gray-400">
          Only the saved configuration entry is removed. Dummy files already created in the game folder stay on disk.
        </p>
      </div>
    </AppDialog>

    <AppDialog
      :open="pendingRemoveSteam"
      title="Remove Steam dummy"
      max-width="max-w-md"
      confirm-label="Remove from Steam"
      danger
      actions
      :busy="actionBusy"
      @close="pendingRemoveSteam = false"
      @confirm="confirmRemoveSteam"
    >
      <div class="space-y-2 leading-relaxed text-gray-600 dark:text-gray-300">
        <p>
          This deletes the generated <span class="font-mono">appmanifest_*.acf</span> and the dummy runner this app
          created for <span class="font-medium">{{ game?.name }}</span>.
        </p>
        <p class="text-xs text-gray-500 dark:text-gray-400">
          Real game files are never touched. If the folder contains anything else (for example a real game), it is
          kept and reported as a warning.
        </p>
      </div>
    </AppDialog>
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
