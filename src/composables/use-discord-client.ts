import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { DiscordClientStatus } from '@/types/types';
import { errorMessage, isTauriRuntime } from '@/lib/runtime';

const EMPTY_STATUS: DiscordClientStatus = {
  official_running: false,
  other_clients: [],
  error: null,
};

const status = ref<DiscordClientStatus>(EMPTY_STATUS);
const isChecking = ref(false);
let initialized = false;
let inflight: Promise<DiscordClientStatus> | null = null;

async function doRefresh(): Promise<DiscordClientStatus> {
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
  if (!inflight) {
    inflight = doRefresh().finally(() => {
      inflight = null;
    });
  }
  return inflight;
}

/** Starts periodic detection (10s) plus re-checks when the window regains focus. */
function initDiscordClientWatcher(): void {
  if (initialized || !isTauriRuntime()) return;
  initialized = true;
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

export function useDiscordClient() {
  return {
    discordStatus: status,
    isCheckingDiscord: isChecking,
    refreshDiscordStatus,
    initDiscordClientWatcher,
  };
}
