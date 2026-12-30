import { computed, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { Game, GameExecutable, RunningProcessInfo } from '@/types';
import { executableKey } from '@/lib/executable-utils';
import { errorMessage, isTauriRuntime } from '@/lib/platform';
import { addLog } from './app-state';
import { pushToast } from './app-state';
import { useVirtualGamepad } from './use-virtual-gamepad';

const { refreshVirtualGamepadStatus } = useVirtualGamepad();

const running = ref<Record<string, RunningProcessInfo>>({});
let listening = false;
let initPromise: Promise<void> | null = null;

function removeRunning(key: string) {
  if (!(key in running.value)) return;
  const next = { ...running.value };
  delete next[key];
  running.value = next;
}

/** Subscribes once to `game-process-exited` events emitted by the Rust backend. */
function initProcessListeners(): Promise<void> {
  if (listening || !isTauriRuntime()) return Promise.resolve();
  listening = true;
  initPromise = listen<{ key: string; code: number | null }>('game-process-exited', (event) => {
    const info = running.value[event.payload.key];
    if (!info) return;
    removeRunning(event.payload.key);
    addLog('info', `${info.gameName} exited (${info.executableName}).`);
    pushToast('info', `${info.gameName} exited.`);
    // The backend reconciles the virtual controller when a dummy exits.
    void refreshVirtualGamepadStatus();
  })
    .then(() => undefined)
    .catch((error) => {
      console.warn('Could not listen for process exit events:', error);
      listening = false;
      initPromise = null;
    });
  return initPromise;
}

/**
 * Starts the dummy executable for a game. For Steam entries the executable is
 * launched from `steam.steam_game_dir`, otherwise from the app's game folder.
 */
async function startProcess(game: Game, executable: GameExecutable): Promise<RunningProcessInfo> {
  const key = executableKey(game.id, executable);
  const workingDir = executable.origin === 'steam' ? executable.steam?.game_dir ?? null : null;
  const pid = await invoke<number | null>('start_game_process', {
    key,
    title: game.name,
    app_id: game.id,
    executable_name: executable.name,
    working_dir: workingDir,
  });
  const info: RunningProcessInfo = {
    key,
    gameId: game.id,
    gameName: game.name,
    executableName: executable.name,
    origin: executable.origin,
    title: game.name,
    pid: pid ?? null,
    startedAt: Date.now(),
  };
  running.value = { ...running.value, [key]: info };
  addLog('info', `Playing ${game.name} (${executable.name}${pid ? `, PID ${pid}` : ''})`);
  // The backend plugs in the virtual controller (if enabled) before resolving.
  void refreshVirtualGamepadStatus();
  return info;
}

async function stopProcess(key: string): Promise<void> {
  const info = running.value[key];
  try {
    await invoke('stop_game_process', { key });
    removeRunning(key);
    void refreshVirtualGamepadStatus();
    if (info) {
      addLog('info', `Stopped ${info.gameName} (${info.executableName}).`);
      pushToast('info', `Stopped ${info.gameName}.`);
    }
  } catch (error) {
    const message = errorMessage(error);
    addLog('error', `Failed to stop process: ${message}`);
    pushToast('error', `Failed to stop process: ${message}`);
  }
}

function isRunning(gameId: string, executable: GameExecutable): boolean {
  return Boolean(running.value[executableKey(gameId, executable)]);
}

export function useRunningProcesses() {
  const runningList = computed(() =>
    Object.values(running.value).sort((a, b) => a.startedAt - b.startedAt),
  );

  return {
    running,
    runningList,
    initProcessListeners,
    startProcess,
    stopProcess,
    isRunning,
  };
}
