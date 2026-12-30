import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { VirtualGamepadStatus } from '@/types';
import { errorMessage, isTauriRuntime } from '@/lib/platform';

const status = ref<VirtualGamepadStatus>({
  supported: true,
  enabled: true,
  active: false,
  error: null,
});
let refreshing: Promise<VirtualGamepadStatus> | null = null;

/** Refreshes the virtual controller status from the Rust backend. */
async function refreshVirtualGamepadStatus(): Promise<VirtualGamepadStatus> {
  if (!isTauriRuntime()) return status.value;
  if (refreshing) return refreshing;
  refreshing = invoke<VirtualGamepadStatus>('get_virtual_gamepad_status')
    .then((next) => {
      status.value = next;
      return next;
    })
    .catch((error) => {
      status.value = { ...status.value, error: errorMessage(error) };
      return status.value;
    })
    .finally(() => {
      refreshing = null;
    });
  return refreshing;
}

/** Saves the toggle in config.json and reconciles the controller with running dummies. */
async function setVirtualGamepadEnabled(enabled: boolean): Promise<VirtualGamepadStatus> {
  const next = await invoke<VirtualGamepadStatus>('set_virtual_gamepad_enabled', { enabled });
  status.value = next;
  return next;
}

export function useVirtualGamepad() {
  return { gamepadStatus: status, refreshVirtualGamepadStatus, setVirtualGamepadEnabled };
}
