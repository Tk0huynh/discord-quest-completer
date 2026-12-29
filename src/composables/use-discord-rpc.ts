import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { errorMessage, isTauriRuntime } from '@/lib/runtime';
import { addLog } from './app-state';
import { pushToast } from './use-toasts';

const isConnected = ref(false);
const isConnecting = ref(false);
const connectedAppId = ref<string | null>(null);

let listening = false;
let initPromise: Promise<void> | null = null;

/** Subscribes once to RPC lifecycle events emitted by the Rust backend. */
function initRpcListeners(): Promise<void> {
  if (listening || !isTauriRuntime()) return Promise.resolve();
  listening = true;
  initPromise = (async () => {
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
    listening = false;
    initPromise = null;
  });
  return initPromise;
}

/** Sends an activity to Discord via the experimental RPC bridge. */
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
