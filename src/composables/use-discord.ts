import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { DiscordClientStatus } from '@/types';
import { errorMessage, isTauriRuntime } from '@/lib/platform';
import { addLog, pushToast } from './app-state';

// ---- Official Discord client detection ------------------------------------

const EMPTY_STATUS: DiscordClientStatus = {
  official_running: false,
  other_clients: [],
  error: null,
};

const status = ref<DiscordClientStatus>(EMPTY_STATUS);
const isChecking = ref(false);
const isOpeningOfficial = ref(false);
let clientWatcherInitialized = false;
let statusInflight: Promise<DiscordClientStatus> | null = null;

export type OpenOfficialDiscordResult = 'running' | 'launched' | 'download';

async function doRefreshStatus(): Promise<DiscordClientStatus> {
  if (!isTauriRuntime()) {
    status.value = {
      official_running: false,
      other_clients: [],
      error: 'Discord client detection only works in the desktop app.',
    };
    return status.value;
  }

  isChecking.value = true;
  try {
    const result = await invoke<DiscordClientStatus>('detect_discord_clients');
    status.value = {
      official_running: Boolean(result?.official_running),
      other_clients: Array.isArray(result?.other_clients) ? result.other_clients : [],
      error: result?.error ?? null,
    };
  } catch (error) {
    status.value = {
      official_running: false,
      other_clients: [],
      error: errorMessage(error),
    };
  } finally {
    isChecking.value = false;
  }
  return status.value;
}

/**
 * Re-checks which Discord clients are running. Concurrent callers share the
 * same in-flight request so a Play click always sees a fresh result.
 */
function refreshDiscordStatus(): Promise<DiscordClientStatus> {
  if (!statusInflight) {
    statusInflight = doRefreshStatus().finally(() => {
      statusInflight = null;
    });
  }
  return statusInflight;
}

/** Starts periodic detection (10s) plus re-checks when the window regains focus. */
function initDiscordClientWatcher(): void {
  if (clientWatcherInitialized || !isTauriRuntime()) return;
  clientWatcherInitialized = true;
  void refreshDiscordStatus();
  window.setInterval(() => {
    if (!document.hidden) void refreshDiscordStatus();
  }, 10_000);
  window.addEventListener('focus', () => {
    void refreshDiscordStatus();
  });
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) void refreshDiscordStatus();
  });
}

/**
 * Opens the official Discord app when it is installed, or the official
 * download page otherwise. Third-party clients cannot receive quest credit,
 * so this is the one-click way to get a compatible client running.
 */
async function openOfficialDiscord(): Promise<OpenOfficialDiscordResult | null> {
  if (!isTauriRuntime()) {
    pushToast('error', 'Opening Discord requires the desktop app.', 5000);
    return null;
  }
  if (isOpeningOfficial.value) return null;
  isOpeningOfficial.value = true;
  try {
    const result = await invoke<OpenOfficialDiscordResult>('open_official_discord');
    addLog('info', `Official Discord action: ${result}.`);
    if (result === 'running') {
      pushToast('info', 'The official Discord app is already running.');
    } else if (result === 'launched') {
      pushToast(
        'success',
        'Opening the official Discord app — log in and keep it open while playing.',
        6000,
      );
    } else {
      pushToast(
        'info',
        'Official Discord is not installed — opened discord.com/download in your browser.',
        7000,
      );
    }
    window.setTimeout(
      () => {
        void refreshDiscordStatus();
      },
      result === 'launched' ? 3000 : 800,
    );
    return result;
  } catch (error) {
    const message = errorMessage(error);
    addLog('error', `Could not open official Discord: ${message}`);
    pushToast('error', `Could not open official Discord: ${message}`, 6000);
    return null;
  } finally {
    isOpeningOfficial.value = false;
  }
}

// ---- Experimental Rich Presence (RPC) bridge ------------------------------

const isConnected = ref(false);
const isConnecting = ref(false);
const connectedAppId = ref<string | null>(null);

let rpcListening = false;
let rpcInitPromise: Promise<void> | null = null;

/** Subscribes once to RPC lifecycle events emitted by the Rust backend. */
function initRpcListeners(): Promise<void> {
  if (rpcListening || !isTauriRuntime()) return Promise.resolve();
  rpcListening = true;
  rpcInitPromise = (async () => {
    const unlisteners: UnlistenFn[] = [];
    unlisteners.push(
      await listen<{ app_id: string }>('client_connecting', (event) => {
        isConnecting.value = true;
        connectedAppId.value = event.payload.app_id;
      }),
    );
    unlisteners.push(
      await listen<{ app_id: string }>('client_connected', (event) => {
        isConnecting.value = false;
        isConnected.value = true;
        connectedAppId.value = event.payload.app_id;
        addLog('info', `Connected to Discord RPC (app ${event.payload.app_id}).`);
      }),
    );
    unlisteners.push(
      await listen<{ app_id: string; error: string }>('client_error', (event) => {
        isConnecting.value = false;
        isConnected.value = false;
        connectedAppId.value = null;
        addLog('error', `Discord RPC error: ${event.payload.error}`);
        pushToast('error', `Discord RPC: ${event.payload.error}`, 6000);
      }),
    );
    unlisteners.push(
      await listen('client_disconnected', () => {
        isConnecting.value = false;
        isConnected.value = false;
        connectedAppId.value = null;
      }),
    );
  })().catch((error) => {
    console.warn('Could not listen for Discord RPC events:', error);
    rpcListening = false;
    rpcInitPromise = null;
  });
  return rpcInitPromise;
}

/** Sends an activity to Discord via the experimental RPC bridge (no quest progress). */
async function connectRpc(activity: Record<string, unknown>): Promise<boolean> {
  const appId = String(activity.app_id ?? '');
  isConnecting.value = true;
  connectedAppId.value = appId;
  try {
    await invoke('connect_to_discord_rpc_3', {
      activity_json: JSON.stringify(activity),
    });
    return true;
  } catch (error) {
    isConnecting.value = false;
    isConnected.value = false;
    connectedAppId.value = null;
    const message = errorMessage(error);
    addLog('error', `Failed to start Discord RPC: ${message}`);
    pushToast('error', `Discord RPC: ${message}`, 6000);
    return false;
  }
}

async function disconnectRpc(): Promise<void> {
  try {
    await invoke('disconnect_from_discord_rpc');
  } catch (error) {
    const message = errorMessage(error);
    addLog('error', `Failed to disconnect Discord RPC: ${message}`);
    pushToast('error', `Discord RPC: ${message}`, 6000);
  }
  isConnecting.value = false;
  isConnected.value = false;
  connectedAppId.value = null;
}

export function useDiscordClient() {
  return {
    discordStatus: status,
    isCheckingDiscord: isChecking,
    isOpeningOfficialDiscord: isOpeningOfficial,
    refreshDiscordStatus,
    openOfficialDiscord,
    initDiscordClientWatcher,
  };
}

export function useDiscordRpc() {
  return {
    isConnected,
    isConnecting,
    connectedAppId,
    initRpcListeners,
    connectRpc,
    disconnectRpc,
  };
}
